use anyhow::Context;
use clap::ArgMatches;
use msbt::Encoding;
use msbt::Endianness;
use rayon::prelude::*;

use std::{
    fs::File,
    io::BufReader,
    path::{Path, PathBuf},
};

use crate::{Result, model::Msyt, subcommand::find_files};

pub fn create(matches: &ArgMatches) -> Result<()> {
    let input_paths: Vec<&str> = matches
        .get_many::<String>("paths")
        .expect("required clap arg")
        .map(|s| s.as_ref())
        .collect();
    let paths: Vec<PathBuf> = if matches.get_flag("dir_mode") {
        find_files(input_paths.iter().cloned(), "msyt")?
    } else {
        input_paths.iter().map(PathBuf::from).collect()
    };

    let endianness = match matches
        .get_one::<String>("platform")
        .expect("required clap arg")
        .as_ref()
    {
        "switch" => Endianness::Little,
        "wiiu" => Endianness::Big,
        _ => unreachable!("clap arg with possible values"),
    };
    let encoding = match matches
        .get_one::<String>("encoding")
        .expect("clap arg with default")
        .as_ref()
    {
        "utf16" => Encoding::Utf16,
        "utf8" => Encoding::Utf8,
        _ => unreachable!("clap arg with possible values"),
    };
    let extension = matches
        .get_one::<String>("extension")
        .expect("clap arg with default");
    let backup = !matches.get_flag("no-backup");
    let output = Path::new(
        matches
            .get_one::<String>("output")
            .expect("required clap arg"),
    );
    if !output.exists() {
        std::fs::create_dir_all(output)
            .with_context(|| format!("could not create dir {}", output.to_string_lossy()))?;
    } else if !output.is_dir() {
        anyhow::bail!("output directory is not a directory");
    }

    paths
        .into_par_iter()
        .map(|path| {
            let msyt_file = File::open(&path)
                .with_context(|| format!("could not open file {}", path.to_string_lossy()))?;
            let msyt: Msyt = serde_yaml::from_reader_with(
                BufReader::new(msyt_file),
                serde_yaml::ReadOptions::serde_yaml(),
            )
            .with_context(|| {
                format!("could not read valid yaml from {}", path.to_string_lossy())
            })?;
            let stripped_path = crate::subcommand::relative_output_path(&input_paths, &path)?;
            let dest_path = output.join(stripped_path).with_extension(extension);
            crate::subcommand::write_atomic(&dest_path, extension, backup, |writer| {
                msyt.write_as_msbt_with_encoding(writer, encoding, endianness)
                    .with_context(|| {
                        format!("could not write msbt to {}", dest_path.to_string_lossy())
                    })
            })?;

            Ok(())
        })
        .collect::<Result<_>>()
}
