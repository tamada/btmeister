use std::fs::File;
use std::path::PathBuf;

use crate::extractors::{read_text, Entry, Extractor};
use crate::{MeisterError, Result};

#[cfg(test)]
use crate::extractors::Format;

pub(super) struct ZipExtractor {}

impl Extractor for ZipExtractor {
    fn read_entries(
        &self,
        archive_file: PathBuf,
        wanted: &dyn Fn(&str) -> bool,
    ) -> Result<Vec<Entry>> {
        let zip_file = File::open(archive_file).map_err(MeisterError::IO)?;
        let mut zip = zip::ZipArchive::new(zip_file).map_err(|e| MeisterError::IO(e.into()))?;

        // Open only the wanted entries.
        // Therefore, the names are available with any compression method and encryption.
        let names = zip
            .file_names()
            .map(|name| match name {
                Ok(name) => Ok(name.into_owned()),
                Err(e) => Err(MeisterError::IO(e.into())),
            })
            .collect::<Result<Vec<String>>>()?;
        let mut result = vec![];
        for (index, name) in names.into_iter().enumerate() {
            // The names of directories end with a slash.
            if name.ends_with('/') {
                continue;
            }
            let content = if wanted(&name) {
                let text = zip
                    .by_index(index)
                    .map_err(std::io::Error::from)
                    .and_then(read_text);
                text.inspect_err(|e| log::warn!("{name}: cannot read the content: {e}"))
                    .ok()
            } else {
                None
            };
            result.push(Entry { name, content });
        }
        Ok(result)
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
