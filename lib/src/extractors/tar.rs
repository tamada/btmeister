use std::io::Read;
use std::{fs::File, path::PathBuf};

use tar::Archive;
use xz2::read::XzDecoder;

use crate::extractors::{read_text, Entry, Extractor};
use crate::{MeisterError, Result};

#[cfg(test)]
use crate::extractors::Format;

pub(super) struct TarExtractor {}
pub(super) struct TarGzExtractor {}
pub(super) struct TarBz2Extractor {}
pub(super) struct TarXzExtractor {}
pub(super) struct TarZstdExtractor {}

impl Extractor for TarExtractor {
    fn read_entries(
        &self,
        archive_file: PathBuf,
        wanted: &dyn Fn(&str) -> bool,
    ) -> Result<Vec<Entry>> {
        match open_tar_file(&archive_file, Ok) {
            Ok(archive) => read_tar(archive, wanted),
            Err(e) => Err(e),
        }
    }

    #[cfg(test)]
    fn format(&self) -> Format {
        Format::Tar
    }
}

impl Extractor for TarGzExtractor {
    fn read_entries(
        &self,
        archive_file: PathBuf,
        wanted: &dyn Fn(&str) -> bool,
    ) -> Result<Vec<Entry>> {
        match open_tar_file(&archive_file, |f| Ok(flate2::read::GzDecoder::new(f))) {
            Ok(archive) => read_tar(archive, wanted),
            Err(e) => Err(e),
        }
    }

    #[cfg(test)]
    fn format(&self) -> Format {
        Format::TarGz
    }
}

impl Extractor for TarBz2Extractor {
    fn read_entries(
        &self,
        archive_file: PathBuf,
        wanted: &dyn Fn(&str) -> bool,
    ) -> Result<Vec<Entry>> {
        match open_tar_file(&archive_file, |f| Ok(bzip2::read::BzDecoder::new(f))) {
            Ok(archive) => read_tar(archive, wanted),
            Err(e) => Err(e),
        }
    }

    #[cfg(test)]
    fn format(&self) -> Format {
        Format::TarBz2
    }
}

impl Extractor for TarXzExtractor {
    fn read_entries(
        &self,
        archive_file: PathBuf,
        wanted: &dyn Fn(&str) -> bool,
    ) -> Result<Vec<Entry>> {
        match open_tar_file(&archive_file, |f| Ok(XzDecoder::new(f))) {
            Err(e) => Err(e),
            Ok(archive) => read_tar(archive, wanted),
        }
    }

    #[cfg(test)]
    fn format(&self) -> Format {
        Format::TarXz
    }
}

impl Extractor for TarZstdExtractor {
    fn read_entries(
        &self,
        archive_file: PathBuf,
        wanted: &dyn Fn(&str) -> bool,
    ) -> Result<Vec<Entry>> {
        match open_tar_file(&archive_file, zstd::Decoder::new) {
            Err(e) => Err(e),
            Ok(archive) => read_tar(archive, wanted),
        }
    }

    #[cfg(test)]
    fn format(&self) -> Format {
        Format::TarZstd
    }
}

fn open_tar_file<F, R: Read>(file: &PathBuf, opener: F) -> Result<Archive<R>>
where
    F: FnOnce(File) -> std::io::Result<R>,
{
    File::open(file)
        .and_then(opener)
        .map(Archive::new)
        .map_err(MeisterError::IO)
}

fn read_tar<R: Read>(
    mut archive: tar::Archive<R>,
    wanted: &dyn Fn(&str) -> bool,
) -> Result<Vec<Entry>> {
    let mut result = vec![];
    for entry in archive.entries().map_err(MeisterError::IO)? {
        let entry = entry.map_err(MeisterError::IO)?;
        let entry_type = entry.header().entry_type();
        // The archives made by "git archive", such as those of GitHub, have a global header.
        if entry_type.is_dir() || entry_type.is_pax_global_extensions() {
            continue;
        }
        // The header has only a part of a long path, so use the path of the entry.
        let name = String::from_utf8_lossy(&entry.path_bytes()).into_owned();
        let content = if wanted(&name) {
            Some(read_text(entry).map_err(MeisterError::IO)?)
        } else {
            None
        };
        result.push(Entry { name, content });
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_list_tar_file() {
        let extractor = TarExtractor {};
        let file = PathBuf::from("../testdata/hello.tar");
        match extractor.list_entries(file) {
            Ok(r) => {
                println!("{r:?}");
                assert_eq!(r.len(), 2);
                assert_eq!(r.first(), Some("hello/Cargo.toml".to_string()).as_ref());
                assert_eq!(r.get(1), Some("hello/src/main.rs".to_string()).as_ref());
            }
            Err(_) => panic!("Error listing archive"),
        }
    }

    #[test]
    fn test_list_tarbz2_file() {
        let extractor = TarBz2Extractor {};
        let file = PathBuf::from("../testdata/hello.tar.bz2");
        match extractor.list_entries(file) {
            Ok(r) => {
                assert_eq!(r.len(), 2);
                assert_eq!(r.first(), Some("hello/Cargo.toml".to_string()).as_ref());
                assert_eq!(r.get(1), Some("hello/src/main.rs".to_string()).as_ref());
            }
            Err(_) => panic!("Error listing archive"),
        }
    }

    #[test]
    fn test_list_targz_file() {
        let extractor = TarGzExtractor {};
        let file = PathBuf::from("../testdata/hello.tar.gz");
        match extractor.list_entries(file) {
            Ok(r) => {
                assert_eq!(r.len(), 2);
                assert_eq!(r.first(), Some("hello/Cargo.toml".to_string()).as_ref());
                assert_eq!(r.get(1), Some("hello/src/main.rs".to_string()).as_ref());
            }
            Err(_) => panic!("Error listing archive"),
        }
    }

    #[test]
    fn test_list_tarxz_file() {
        let extractor = TarXzExtractor {};
        let file = PathBuf::from("../testdata/hello.tar.xz");
        match extractor.list_entries(file) {
            Ok(r) => {
                assert_eq!(r.len(), 2);
                assert_eq!(r.first(), Some("hello/Cargo.toml".to_string()).as_ref());
                assert_eq!(r.get(1), Some("hello/src/main.rs".to_string()).as_ref());
            }
            Err(_) => panic!("Error listing archive"),
        }
    }

    #[test]
    fn test_list_tarzstd_file() {
        let extractor = TarZstdExtractor {};
        let file = PathBuf::from("../testdata/hello.tar.zst");
        match extractor.list_entries(file) {
            Ok(r) => {
                assert_eq!(r.len(), 2);
                assert_eq!(r.first(), Some("hello/Cargo.toml".to_string()).as_ref());
                assert_eq!(r.get(1), Some("hello/src/main.rs".to_string()).as_ref());
            }
            Err(_) => panic!("Error listing archive"),
        }
    }

    #[test]
    fn test_list_tar_skips_directories() {
        let mut builder = tar::Builder::new(vec![]);
        for (path, entry_type) in [
            ("p/Makefile", tar::EntryType::Directory),
            ("p/Cargo.toml", tar::EntryType::Regular),
        ] {
            let mut header = tar::Header::new_gnu();
            header.set_entry_type(entry_type);
            header.set_size(0);
            builder
                .append_data(&mut header, path, std::io::empty())
                .unwrap();
        }
        let data = builder.into_inner().unwrap();
        let entries = read_tar(Archive::new(data.as_slice()), &|_| false).unwrap();
        let names = entries.iter().map(|e| e.name.as_str()).collect::<Vec<_>>();
        assert_eq!(vec!["p/Cargo.toml"], names);
    }

    #[test]
    fn test_list_tar_with_long_path() {
        let path = format!("{}/{}/Cargo.toml", "a".repeat(90), "b".repeat(90));
        let mut builder = tar::Builder::new(vec![]);
        let mut header = tar::Header::new_gnu();
        header.set_size(0);
        builder
            .append_data(&mut header, &path, std::io::empty())
            .unwrap();
        let data = builder.into_inner().unwrap();
        let entries = read_tar(Archive::new(data.as_slice()), &|_| false).unwrap();
        let names = entries.iter().map(|e| &e.name).collect::<Vec<_>>();
        assert_eq!(vec![&path], names);
    }

    #[test]
    fn test_format() {
        let e1 = TarExtractor {};
        assert_eq!(e1.format(), Format::Tar);

        let e2 = TarGzExtractor {};
        assert_eq!(e2.format(), Format::TarGz);

        let e3 = TarBz2Extractor {};
        assert_eq!(e3.format(), Format::TarBz2);

        let e4 = TarXzExtractor {};
        assert_eq!(e4.format(), Format::TarXz);

        let e5 = TarZstdExtractor {};
        assert_eq!(e5.format(), Format::TarZstd);
    }
}
