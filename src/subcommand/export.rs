use anyhow::Context;
use clap::ArgMatches;
use indexmap::IndexMap;
use msbt::{Msbt, section::Atr1};
use rayon::prelude::*;

use std::{
    fs::File,
    io::{BufReader, Write},
    path::{Path, PathBuf},
};

use crate::{
    Result,
    model::{Entry, MsbtInfo, Msyt, ato1_bytes, attribute_at, tsy1_bytes},
    subcommand::find_files,
};

pub fn export(matches: &ArgMatches) -> Result<()> {
    let input_paths: Vec<&str> = matches
        .get_many::<String>("paths")
        .expect("required clap arg")
        .map(|s| s.as_ref())
        .collect();
    let paths: Vec<PathBuf> = if matches.get_flag("dir_mode") {
        find_files(input_paths.iter().map(Clone::clone), "msbt")?
    } else {
        input_paths.iter().map(PathBuf::from).collect()
    };
    let output_path = matches.get_one::<String>("output").map(Path::new);

    paths
        .into_par_iter()
        .map(|path| {
            let msbt_file = File::open(&path)
                .with_context(|| format!("could not open {}", path.to_string_lossy()))?;
            let msbt = Msbt::from_reader(BufReader::new(msbt_file)).with_context(|| {
                format!("could not read msbt file at {}", path.to_string_lossy())
            })?;

            let lbl1 = match msbt.lbl1() {
                Some(lbl) => lbl,
                None => {
                    return Err(anyhow::anyhow!(
                        "invalid msbt: missing lbl1: {}",
                        path.to_string_lossy()
                    ));
                }
            };

            let mut entries = IndexMap::with_capacity(lbl1.labels().len());

            for label in lbl1.labels() {
                let mut all_content = Vec::new();

                let raw_value = msbt.label_value_raw(label).ok_or_else(|| {
                    anyhow::format_err!(
                        "invalid msbt at {}: missing string for label {}",
                        path.to_string_lossy(),
                        label.name(),
                    )
                })?;
                let mut parts = crate::botw::parse_controls(msbt.header(), raw_value)
                    .with_context(|| {
                        format!(
                            "could not parse control sequences in {}",
                            path.to_string_lossy()
                        )
                    })?;
                all_content.append(&mut parts);
                let entry = Entry {
                    attributes: attribute_at(&msbt, label.index() as usize)?,
                    contents: all_content,
                };
                entries.insert(label.name().to_string(), entry);
            }

            entries.sort_keys();

            let msyt = Msyt {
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
            };

            let dest = match output_path {
                Some(output) => {
                    let stripped_path =
                        crate::subcommand::relative_output_path(&input_paths, &path)?;
                    output.join(stripped_path).with_extension("msyt")
                }
                None => path.with_extension("msyt"),
            };
            crate::subcommand::write_atomic(&dest, "msyt", false, |writer| {
                serde_yaml::to_writer_with(
                    &mut *writer,
                    &msyt,
                    serde_yaml::WriteOptions::serde_yaml(),
                )
                .with_context(|| "could not write yaml to file")?;
                writer
                    .write_all(b"\n")
                    .with_context(|| "could not write final newline to file")
            })?;

            Ok(())
        })
        .collect::<Result<_>>()
}
