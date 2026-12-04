use crate::Result;

use glob::glob;
use std::{
    fs::{self, File},
    io::{BufWriter, Write},
    path::{Path, PathBuf},
};

pub mod create;
pub mod export;
pub mod import;

pub use self::{create::create, export::export, import::import};

pub fn find_files<'a>(paths: impl Iterator<Item = &'a str>, ext: &str) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for input in paths {
        for path in glob(&format!("{input}/**/*.{ext}"))? {
            files.push(path?);
        }
    }
    Ok(files)
}

pub(crate) fn relative_output_path(inputs: &[&str], path: &Path) -> Result<PathBuf> {
    for input in inputs {
        let input_path = Path::new(input);
        if input_path.is_dir() {
            if let Ok(relative) = path.strip_prefix(input_path) {
                return Ok(relative.to_path_buf());
            }
        } else if path == input_path {
            return path
                .file_name()
                .map(PathBuf::from)
                .ok_or_else(|| anyhow::anyhow!("input path has no filename: {input}"));
        }
    }
    Err(anyhow::anyhow!(
        "no input path works as a prefix on {}",
        path.to_string_lossy()
    ))
}

pub(crate) fn write_atomic<F>(path: &Path, extension: &str, backup: bool, write: F) -> Result<()>
where
    F: FnOnce(&mut BufWriter<File>) -> Result<()>,
{
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let temporary = path.with_extension(format!("{extension}.tmp-{}", std::process::id()));
    let result = (|| {
        let mut writer = BufWriter::new(File::create(&temporary)?);
        write(&mut writer)?;
        writer.flush()?;

        if backup && path.exists() {
            let backup_path = path.with_extension(format!("{extension}.bak"));
            if backup_path.exists() {
                fs::remove_file(&backup_path)?;
            }
            fs::rename(path, backup_path)?;
        } else if !backup && path.exists() {
            fs::remove_file(path)?;
        }
        Ok(fs::rename(&temporary, path)?)
    })();
    if result.is_err() {
        let _ = fs::remove_file(temporary);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_write_preserves_the_original() {
        let directory = std::env::temp_dir().join(format!("msyt-atomic-{}", std::process::id()));
        fs::create_dir_all(&directory).unwrap();
        let path = directory.join("message.msbt");
        fs::write(&path, b"original").unwrap();

        let result = write_atomic(&path, "msbt", true, |writer| {
            writer.write_all(b"replacement")?;
            Err(anyhow::anyhow!("injected failure"))
        });

        assert!(result.is_err());
        assert_eq!(fs::read(&path).unwrap(), b"original");
        assert!(!path.with_extension("msbt.bak").exists());
        fs::remove_dir_all(directory).unwrap();
    }
}
