use super::Control4;
use crate::{
    Result,
    botw::{Control, RawControl, SubControl},
};

use anyhow::Context;

use msbt::{Encoding, Header};

use serde::{Deserialize, Serialize};

use std::io::{Cursor, Read, Write};

#[derive(Debug, Deserialize, Serialize, PartialEq, Clone)]
pub struct Control4_0 {
    field_1: u16,
    string: String,
}

impl SubControl for Control4_0 {
    fn marker(&self) -> u16 {
        0
    }

    fn parse(header: &Header, mut reader: &mut Cursor<&[u8]>) -> Result<Control> {
        let field_1 = header
            .endianness()
            .read_u16(&mut reader)
            .with_context(|| "could not read field_1")?;
        let str_len = header
            .endianness()
            .read_u16(&mut reader)
            .with_context(|| "could not read string length")?;

        let mut str_bytes = vec![0; str_len as usize];
        reader
            .read_exact(&mut str_bytes)
            .with_context(|| "could not read string bytes")?;

        let string = match header.encoding() {
            Encoding::Utf16 => {
                let utf16_str: Vec<u16> = str_bytes
                    .chunks(2)
                    .map(|bs| header.endianness().read_u16(bs).map_err(Into::into))
                    .collect::<Result<_>>()
                    .with_context(|| "could not read u16s from string bytes")?;
                String::from_utf16(&utf16_str).with_context(|| "could not parse utf-16 string")?
            }
            Encoding::Utf8 => String::from_utf8(if str_bytes.ends_with(&[0]) {
                str_bytes[..str_bytes.len() - 1].to_vec()
            } else {
                str_bytes
            })
            .with_context(|| "could not parse utf-8 string")?,
            Encoding::Utf32 => anyhow::bail!("UTF-32 is not supported by BotW tag processing"),
        };

        Ok(Control::Raw(RawControl::Four(Control4::Zero(Control4_0 {
            field_1,
            string,
        }))))
    }

    fn write(&self, header: &Header, mut writer: &mut dyn Write) -> Result<()> {
        header
            .endianness()
            .write_u16(&mut writer, self.field_1)
            .with_context(|| "could not write field_1")?;

        let str_bytes = match header.encoding() {
            Encoding::Utf16 | Encoding::Utf8 => header
                .encoding()
                .encode(&self.string, header.endianness())?,
            Encoding::Utf32 => anyhow::bail!("UTF-32 is not supported by BotW tag processing"),
        };

        header
            .endianness()
            .write_u16(&mut writer, str_bytes.len() as u16)
            .with_context(|| "could not write string bytes length")?;
        writer
            .write_all(&str_bytes)
            .with_context(|| "could not write string bytes")?;

        Ok(())
    }
}
