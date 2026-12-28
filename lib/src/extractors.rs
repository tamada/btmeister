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
    build_extractor(format)?.read_entries(archive_file, wanted)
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
            let name = file_name.to_str().unwrap().to_lowercase();
            for ext in exts().iter() {
                if name.ends_with(&ext.1) {
                    return Ok(ext.0.clone());
                }
            }
            Err(MeisterError::UnsupportedArchiveFormat(
                file_name.to_str().unwrap().to_string(),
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
