mod tar;
mod zip;

use crate::{MeisterError, Result};
use std::{ffi::OsStr, io::Read, path::PathBuf};

/// The maximum size to read from a file. The files to read are small text files.
pub(crate) const MAX_CONTENT_SIZE: u64 = 1024 * 1024;

/// An entry of an archive, except for directories.
pub(crate) struct Entry {
    pub(crate) name: String,
    /// The content of the entry if it is requested and readable.
    pub(crate) content: Option<String>,
}

trait Extractor {
    /// Returns the entries in the archive, except for directories.
    /// The contents are read only from the entries whose name satisfies `wanted`.
    fn read_entries(
        &self,
        archive_file: PathBuf,
        wanted: &dyn Fn(&str) -> bool,
    ) -> Result<Vec<Entry>>;

    #[cfg(test)]
    fn list_entries(&self, archive_file: PathBuf) -> Result<Vec<String>> {
        let entries = self.read_entries(archive_file, &|_| false)?;
        Ok(entries.into_iter().map(|entry| entry.name).collect())
    }

    #[cfg(test)]
    fn format(&self) -> Format;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Format {
    Tar,
    TarGz,
    TarBz2,
    TarXz,
    TarZstd,
    Zip,
}

pub(crate) fn read_entries(
    archive_file: PathBuf,
    wanted: &dyn Fn(&str) -> bool,
) -> Result<Vec<Entry>> {
    let format = find_format(archive_file.clone())?;
    let extractor = build_extractor(format)?;
    extractor
        .read_entries(archive_file.clone(), wanted)
        .map_err(|e| match e {
            // Show which archive is broken or unreadable.
            MeisterError::IO(e) => {
                let message = format!("{}: {e}", archive_file.display());
                MeisterError::IO(std::io::Error::new(e.kind(), message))
            }
            e => e,
        })
}

/// Reads the text. Broken characters are replaced, and the rest over the limit is ignored.
pub(crate) fn read_text<R: Read>(reader: R) -> std::io::Result<String> {
    let mut buffer = vec![];
    reader.take(MAX_CONTENT_SIZE).read_to_end(&mut buffer)?;
    Ok(String::from_utf8_lossy(&buffer).into_owned())
}

fn build_extractor(format: Format) -> Result<Box<dyn Extractor>> {
    use tar::{TarBz2Extractor, TarExtractor, TarGzExtractor, TarXzExtractor, TarZstdExtractor};
    use zip::ZipExtractor;

    match format {
        Format::Tar => Ok(Box::new(TarExtractor {})),
        Format::TarGz => Ok(Box::new(TarGzExtractor {})),
        Format::TarBz2 => Ok(Box::new(TarBz2Extractor {})),
        Format::TarXz => Ok(Box::new(TarXzExtractor {})),
        Format::TarZstd => Ok(Box::new(TarZstdExtractor {})),
        Format::Zip => Ok(Box::new(ZipExtractor {})),
    }
}

fn find_format(path: PathBuf) -> Result<Format> {
    find_format_impl(path.file_name())
}

fn find_format_impl(file_name: Option<&OsStr>) -> Result<Format> {
    match file_name {
        Some(file_name) => {
            let file_name = file_name.to_string_lossy();
            let name = file_name.to_lowercase();
            for ext in exts().iter() {
                if name.ends_with(&ext.1) {
                    return Ok(ext.0.clone());
                }
            }
            Err(MeisterError::UnsupportedArchiveFormat(
                file_name.to_string(),
            ))
        }
        None => Err(MeisterError::NoProjectSpecified()),
    }
}

pub(super) fn exts() -> Vec<(Format, String)> {
    vec![
        (Format::Tar, String::from(".tar")),
        (Format::TarGz, String::from(".tar.gz")),
        (Format::TarGz, String::from(".tgz")),
        (Format::TarBz2, String::from(".tar.bz2")),
        (Format::TarBz2, String::from(".tbz2")),
        (Format::TarXz, String::from(".tar.xz")),
        (Format::TarXz, String::from(".txz")),
        (Format::TarZstd, String::from(".tar.zst")),
        (Format::TarZstd, String::from(".tzst")),
        (Format::Zip, String::from(".zip")),
        (Format::Zip, String::from(".jar")),
        (Format::Zip, String::from(".war")),
        (Format::Zip, String::from(".ear")),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    const FORMATS: [&str; 6] = ["tar", "tar.gz", "tar.bz2", "tar.xz", "tar.zst", "zip"];

    /// Writes the data to a file, and returns the message of the error in reading it.
    fn error_message(name: &str, data: &[u8]) -> String {
        let dir = std::env::temp_dir().join(format!("btmeister-{name}-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let file = dir.join(name);
        std::fs::write(&file, data).unwrap();
        let result = read_entries(file.clone(), &|_| true);
        std::fs::remove_dir_all(&dir).unwrap();
        match result {
            Err(MeisterError::IO(e)) => e.to_string(),
            Err(e) => panic!("{name}: unexpected error: {e:?}"),
            Ok(_) => panic!("{name}: no error"),
        }
    }

    #[test]
    fn test_garbage() {
        for format in FORMATS {
            let name = format!("garbage.{format}");
            assert!(error_message(&name, b"This is not an archive.").contains(&name));
        }
    }

    #[test]
    fn test_truncated() {
        for format in FORMATS {
            let original = if format == "zip" {
                "fibonacci"
            } else {
                "hello"
            };
            let data = std::fs::read(format!("../testdata/{original}.{format}")).unwrap();
            let name = format!("truncated.{format}");
            assert!(error_message(&name, &data[..data.len() / 2]).contains(&name));
        }
    }

    #[test]
    fn test_missing_file() {
        for format in FORMATS {
            let file = PathBuf::from(format!("../testdata/missing.{format}"));
            assert!(matches!(
                read_entries(file, &|_| false),
                Err(MeisterError::IO(e)) if e.kind() == std::io::ErrorKind::NotFound
            ));
        }
    }
}
