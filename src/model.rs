use crate::{Result, botw::Control};

use anyhow::Context;
use indexmap::IndexMap;
use msbt::Endianness;
use msbt::{Encoding, Header, Msbt, builder::MsbtBuilder, section::Atr1};
use serde::{Deserialize, Serialize};

use std::{
    collections::BTreeMap,
    convert::TryFrom,
    io::{BufWriter, Read, Seek},
    path::Path,
};

#[derive(Debug, Deserialize, Serialize, PartialEq, Clone)]
pub struct Msyt {
    #[serde(flatten)]
    pub msbt: MsbtInfo,
    pub entries: IndexMap<String, Entry>,
}

#[derive(Debug, Deserialize, Serialize, PartialEq, Clone)]
pub struct MsbtInfo {
    pub group_count: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub atr1_unknown: Option<u32>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "crate::util::option_serde_base64"
    )]
    pub ato1: Option<Vec<u8>>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "crate::util::option_serde_base64"
    )]
    pub tsy1: Option<Vec<u8>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nli1: Option<Nli1>,
}

#[derive(Debug, Deserialize, Serialize, PartialEq, Clone)]
pub struct Entry {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attributes: Option<String>,
    pub contents: Vec<Content>,
}

#[derive(Debug, Deserialize, Serialize, PartialEq, Clone)]
pub struct Nli1 {
    pub id_count: u32,
    pub global_ids: BTreeMap<u32, u32>,
}

pub(crate) fn attribute_at(msbt: &Msbt, index: usize) -> Result<Option<String>> {
    let Some(attributes) = msbt.atr1() else {
        return Ok(None);
    };
    // BotW sometimes declares attributes but leaves the container empty.
    if attributes.raw_data().is_empty() {
        return Ok(None);
    }
    let value = attributes.string(index, msbt.header().encoding(), msbt.header().endianness())?;
    Ok(Some(crate::util::strip_nul(&value).to_string()))
}

pub(crate) fn ato1_bytes(msbt: &Msbt) -> Option<Vec<u8>> {
    msbt.ato1().map(|section| {
        let mut bytes = Vec::with_capacity(section.offsets().len() * 4);
        for &offset in section.offsets() {
            bytes.extend_from_slice(&msbt.header().endianness().u32_to_bytes(offset as u32));
        }
        bytes
    })
}

pub(crate) fn tsy1_bytes(msbt: &Msbt) -> Option<Vec<u8>> {
    msbt.tsy1().map(|section| {
        let mut bytes = Vec::with_capacity(section.style_indices().len() * 4);
        for &index in section.style_indices() {
            bytes.extend_from_slice(&msbt.header().endianness().u32_to_bytes(index));
        }
        bytes
    })
}

fn decode_u32s(bytes: &[u8], endianness: Endianness) -> Result<Vec<u32>> {
    if bytes.len() & 3 != 0 {
        anyhow::bail!("MSBT numeric section length is not a multiple of four");
    }
    Ok(bytes
        .chunks(4)
        .map(|chunk| endianness.u32_from_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]))
        .collect())
}

fn decode_i32s(bytes: &[u8], endianness: Endianness) -> Result<Vec<i32>> {
    Ok(decode_u32s(bytes, endianness)?
        .into_iter()
        .map(|value| value as i32)
        .collect())
}

#[derive(Debug, Deserialize, Serialize, PartialEq, Clone)]
#[serde(rename_all = "snake_case")]
pub enum Content {
    Text(String),
    Control(Control),
}

impl Content {
    pub fn write_all(header: &Header, contents: &[Content]) -> Result<Vec<u8>> {
        let mut buf = Vec::new();

        if header.encoding() == Encoding::Utf32 {
            anyhow::bail!("UTF-32 is not supported by BotW tag processing");
        }
        for content in contents {
            match *content {
                Content::Text(ref text) => {
                    buf.extend_from_slice(&header.encoding().encode(text, header.endianness())?);
                }
                Content::Control(ref control) => control.write(header, &mut buf)?,
            }
        }

        let new_len = buf
            .len()
            .checked_add(header.encoding().code_unit_width())
            .ok_or_else(|| anyhow::anyhow!("encoded message is too large"))?;
        buf.resize(new_len, 0);
        Ok(buf)
    }
}

#[allow(dead_code)]
impl Msyt {
    pub fn write_as_msbt<W: std::io::Write>(
        self,
        writer: &mut W,
        endianness: Endianness,
    ) -> Result<()> {
        self.write_as_msbt_with_encoding(writer, Encoding::Utf16, endianness)
    }

    pub fn write_as_msbt_with_encoding<W: std::io::Write>(
        self,
        writer: &mut W,
        encoding: Encoding,
        endianness: Endianness,
    ) -> Result<()> {
        let msbt = self.try_into_msbt_with_encoding(encoding, endianness)?;
        msbt.write_to(BufWriter::new(writer))
            .with_context(|| "could not write msbt to {}")?;
        Ok(())
    }

    pub fn try_into_msbt(self, endianness: Endianness) -> Result<Msbt> {
        self.try_into_msbt_with_encoding(Encoding::Utf16, endianness)
    }

    pub fn try_into_msbt_with_encoding(
        self,
        encoding: Encoding,
        endianness: Endianness,
    ) -> Result<Msbt> {
        let mut builder = MsbtBuilder::new(endianness, encoding, Some(self.msbt.group_count))?;
        if let Some(unknown_bytes) = self.msbt.ato1 {
            builder = builder.ato1(msbt::section::Ato1::new(decode_i32s(
                &unknown_bytes,
                endianness,
            )?))?;
        }
        if let Some(attribute_size) = self.msbt.atr1_unknown {
            // ATR1 should have exactly the same amount of entries as TXT2. In the BotW files, sometimes
            // an ATR1 section is specified to have that amount but the section is actually empty. For
            // self's purposes, if the self does not contain the same amount of attributes as it does
            // text entries (i.e. not every label has an `attributes` node), it will be assumed that the
            // ATR1 section should specify that it has the correct amount of entries but actually be
            // empty.
            let strings: Option<Vec<&str>> = self
                .entries
                .iter()
                .map(|(_, entry)| entry.attributes.as_deref())
                .collect();
            let has_strings = strings.as_ref().is_some_and(|strings| !strings.is_empty());
            if has_strings {
                if attribute_size != 4 {
                    anyhow::bail!("BotW string attributes must have a size of four");
                }
                builder = builder.atr1(msbt::section::Atr1::from_strings(
                    strings.unwrap(),
                    encoding,
                    endianness,
                )?)?;
            } else {
                let count = u32::try_from(self.entries.len())?;
                builder = builder.atr1(msbt::section::Atr1::from_raw_parts(
                    count,
                    attribute_size,
                    Vec::new(),
                ))?;
            }
        }
        if let Some(unknown_bytes) = self.msbt.tsy1 {
            builder = builder.tsy1(msbt::section::Tsy1::new(decode_u32s(
                &unknown_bytes,
                endianness,
            )?))?;
        }
        if let Some(nli1) = self.msbt.nli1 {
            let entries = nli1.global_ids.into_iter().map(|(message_id, txt2_index)| {
                msbt::section::Nli1Entry {
                    message_id,
                    txt2_index,
                }
            });
            builder = builder.nli1(msbt::section::Nli1::new(entries))?;
        }
        for (label, entry) in self.entries.into_iter() {
            let new_val = Content::write_all(builder.header(), &entry.contents)?;
            builder = builder.add_label(label, new_val)?;
        }
        Ok(builder.build()?)
    }

    pub fn into_msbt_bytes(self, endianness: Endianness) -> Result<Vec<u8>> {
        let mut data: Vec<u8> = vec![];
        self.write_as_msbt(&mut data, endianness)?;
        Ok(data)
    }

    pub fn into_msbt_bytes_with_encoding(
        self,
        encoding: Encoding,
        endianness: Endianness,
    ) -> Result<Vec<u8>> {
        let mut data: Vec<u8> = vec![];
        self.write_as_msbt_with_encoding(&mut data, encoding, endianness)?;
        Ok(data)
    }

    pub fn from_msbt_reader<R: Read + Seek>(reader: R) -> Result<Self> {
        Self::try_from(Msbt::from_reader(reader)?)
    }

    pub fn from_msbt_bytes<B: AsRef<[u8]>>(bytes: B) -> Result<Self> {
        Self::try_from(Msbt::from_slice(bytes.as_ref())?)
    }

    pub fn from_msbt_file<P: AsRef<Path>>(file: P) -> Result<Self> {
        Self::from_msbt_bytes(std::fs::read(file)?)
    }
}

impl TryFrom<Msbt> for Msyt {
    type Error = anyhow::Error;
    fn try_from(msbt: Msbt) -> Result<Msyt> {
        let lbl1 = match msbt.lbl1() {
            Some(lbl) => lbl,
            None => anyhow::bail!("invalid msbt: missing lbl1"),
        };

        let mut entries = IndexMap::with_capacity(lbl1.labels().len());

        for label in lbl1.labels() {
            let mut all_content = Vec::new();

            let raw_value = msbt.label_value_raw(label).ok_or_else(|| {
                anyhow::format_err!("invalid msbt: missing string for label {}", label.name(),)
            })?;
            let mut parts = crate::botw::parse_controls(msbt.header(), raw_value)
                .with_context(|| "could not parse control sequences")?;
            all_content.append(&mut parts);
            let entry = Entry {
                attributes: attribute_at(&msbt, label.index() as usize)?,
                contents: all_content,
            };
            entries.insert(label.name().to_string(), entry);
        }

        entries.sort_keys();

        Ok(Msyt {
            entries,
            msbt: MsbtInfo {
                group_count: lbl1.group_count(),
                atr1_unknown: msbt.atr1().map(Atr1::attribute_size),
                ato1: ato1_bytes(&msbt),
                tsy1: tsy1_bytes(&msbt),
                nli1: msbt.nli1().map(|section| crate::model::Nli1 {
                    id_count: section.len() as u32,
                    global_ids: section
                        .entries()
                        .iter()
                        .map(|entry| (entry.message_id, entry.txt2_index))
                        .collect(),
                }),
            },
        })
    }
}
