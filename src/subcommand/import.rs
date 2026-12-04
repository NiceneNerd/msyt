use anyhow::Context;
use clap::ArgMatches;
use msbt::Msbt;
use rayon::prelude::*;

use std::{
    fs::File,
    io::BufReader,
    path::{Path, PathBuf},
};

use crate::{
    Result,
    model::{Content, Msyt},
    subcommand::find_files,
};

#[derive(serde::Deserialize)]
struct LegacyMsyt(#[serde(with = "serde_yaml::with::singleton_map_recursive")] Msyt);

pub fn import(matches: &ArgMatches) -> Result<()> {
    let input_paths: Vec<&str> = matches
        .get_many::<String>("paths")
        .expect("required clap arg")
        .map(|s| s.as_ref())
        .collect();
    let paths: Vec<PathBuf> = if matches.get_flag("dir_mode") {
        find_files(input_paths.iter().map(Clone::clone), "msyt")?
    } else {
        input_paths.iter().map(PathBuf::from).collect()
    };
    let output_path = matches.get_one::<String>("output").map(Path::new);

    let extension = matches
        .get_one::<String>("extension")
        .expect("clap arg with default");
    let backup = !matches.get_flag("no-backup");

    paths
        .into_par_iter()
        .map(|path| {
            let msyt_file = File::open(&path)?;
            let msyt: Msyt = serde_yaml::from_reader_with(
                BufReader::new(msyt_file),
                serde_yaml::ReadOptions::serde_yaml(),
            )
            .or_else(|error| {
                let legacy: LegacyMsyt = serde_yaml::from_reader_with(
                    BufReader::new(File::open(&path)?),
                    serde_yaml::ReadOptions::serde_yaml(),
                )
                .context(error)?;
                Ok::<Msyt, anyhow::Error>(legacy.0)
            })?;

            let msbt_path = path.with_extension("msbt");
            let msbt_file = File::open(&msbt_path)?;

            let mut msbt = Msbt::from_reader(BufReader::new(msbt_file))?;

            for (key, entry) in msyt.entries {
                let new_val = Content::write_all(msbt.header(), &entry.contents)?;
                let index = msbt
                    .lbl1()
                    .and_then(|labels| labels.labels().iter().find(|label| label.name() == key))
                    .map(|label| label.index() as usize);
                if let Some(index) = index {
                    let Some(text) = msbt.txt2_mut() else {
                        anyhow::bail!("could not set raw string at index {index}");
                    };
                    let Some(value) = text.get_mut(index) else {
                        anyhow::bail!("could not set raw string at index {index}");
                    };
                    *value = new_val;
                }
            }

            let dest_path = match output_path {
                Some(output) => {
                    let stripped_path =
                        crate::subcommand::relative_output_path(&input_paths, &path)?;
                    output.join(stripped_path).with_extension(extension)
                }
                None => path.with_extension(extension),
            };
            crate::subcommand::write_atomic(&dest_path, extension, backup, |writer| {
                Ok(msbt.write_to(writer)?)
            })?;

            Ok(())
        })
        .collect::<Result<_>>()
}
