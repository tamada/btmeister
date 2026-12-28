use std::fs::File;
use std::path::PathBuf;

use crate::extractors::Extractor;
use crate::{MeisterError, Result};

#[cfg(test)]
use crate::extractors::Format;

pub(super) struct ZipExtractor {}

impl Extractor for ZipExtractor {
    fn list_entries(&self, archive_file: PathBuf) -> Result<Vec<String>> {
        let zip_file = File::open(archive_file).unwrap();
        let zip = zip::ZipArchive::new(zip_file).unwrap();

        // Read only the names, without opening the entries.
        // Therefore, any compression method and encrypted entries are accepted.
        zip.file_names()
            // The names of directories end with a slash.
            .filter(|name| !matches!(name, Ok(name) if name.ends_with('/')))
            .map(|name| match name {
                Ok(name) => Ok(name.into_owned()),
                Err(e) => Err(MeisterError::IO(e.into())),
            })
            .collect()
    }

    #[cfg(test)]
    fn format(&self) -> Format {
        Format::Zip
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn test_list_archives() {
        let extractor = ZipExtractor {};
        let file = PathBuf::from("../testdata/fibonacci.zip");
        match extractor.list_entries(file) {
            Ok(r) => {
                assert!(r.contains(&"fibonacci/.gitignore".to_string()));
                assert!(r.contains(&"fibonacci/build.gradle".to_string()));
                assert!(r.iter().all(|name| !name.ends_with('/')), "{r:?}");
            }
            Err(_) => panic!("Error listing archive"),
        }
    }

    #[test]
    fn test_list_encrypted_archive() {
        let extractor = ZipExtractor {};
        let entries = extractor
            .list_entries(PathBuf::from("../testdata/encrypted.zip"))
            .unwrap();
        assert_eq!(vec!["hello/Cargo.toml"], entries);
    }

    #[test]
    fn test_format() {
        let e = ZipExtractor {};
        assert_eq!(e.format(), Format::Zip);
    }
}
