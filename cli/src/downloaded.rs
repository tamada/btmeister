//! The definitions downloaded from the site by `--update-defs`.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use btmeister::defs::{self, BuildToolDefs};
use btmeister::{Meister, MeisterError, Result};
use serde::{Deserialize, Serialize};

use crate::defs_builder::{user_defs_path, with_path};

const BASE_URL: &str = "https://tamada.github.io/btmeister/api/v1";

/// The version is in the same file as the definitions, so that they always match.
#[derive(Serialize, Deserialize)]
pub(crate) struct Downloaded {
    pub(crate) version: String,
    pub(crate) definitions: BuildToolDefs,
}

/// Returns the path of the downloaded definitions. It is in the same directory as the user definitions.
fn downloaded_path() -> Option<PathBuf> {
    user_defs_path().map(|path| path.with_file_name("downloaded.json"))
}

/// Returns the downloaded definitions if they are newer than the built-in ones.
pub(crate) fn load() -> Result<Option<Downloaded>> {
    match downloaded_path() {
        Some(path) => load_from(&path, &defs::embedded_version()),
        None => Ok(None),
    }
}

fn load_from(path: &Path, embedded: &str) -> Result<Option<Downloaded>> {
    let content = match std::fs::read(path) {
        Ok(content) => content,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(with_path(path, MeisterError::IO(e))),
    };
    let downloaded = serde_json::from_slice::<Downloaded>(&content)
        .map_err(|e| with_path(path, MeisterError::Json(e)))?;
    if parse_version(&downloaded.version)? > parse_version(embedded)? {
        log::info!("load downloaded definition from {:?}", path.display());
        Ok(Some(downloaded))
    } else {
        log::debug!("{}: not newer than the built-in one", path.display());
        Ok(None)
    }
}

/// Parses a version, such as `2026-12-31` and `2026-12-31.2`, into comparable numbers.
fn parse_version(version: &str) -> Result<Vec<u32>> {
    let numbers = version
        .split(['-', '.'])
        .map(str::parse)
        .collect::<std::result::Result<Vec<u32>, _>>();
    match numbers {
        Ok(numbers) if (3..=4).contains(&numbers.len()) => Ok(numbers),
        _ => Err(MeisterError::Fatal(format!(
            "{version}: invalid version of the definitions"
        ))),
    }
}

/// Downloads the latest definitions if they are newer than the ones in use. Returns the message for the user.
pub(crate) fn update() -> Result<String> {
    let path = downloaded_path().ok_or_else(|| {
        MeisterError::Fatal("the configuration directory is not found".to_string())
    })?;
    update_with(&path, &defs::embedded_version(), download)
}

fn update_with(
    path: &Path,
    embedded: &str,
    download: impl Fn(&str) -> Result<Vec<u8>>,
) -> Result<String> {
    // A broken file is replaced, so its error is not reported.
    let current = match load_from(path, embedded) {
        Ok(Some(downloaded)) => downloaded.version,
        _ => embedded.to_string(),
    };
    let versions: Vec<String> =
        serde_json::from_slice(&download("versions/")?).map_err(MeisterError::Json)?;
    let latest = versions
        .first()
        .ok_or_else(|| MeisterError::Fatal("no definitions are published".to_string()))?;
    if parse_version(latest)? <= parse_version(&current)? {
        return Ok(format!("The definitions are up to date ({current})."));
    }
    let content = download(&format!("buildtools/{latest}/"))?;
    validate(&content)?;
    let downloaded = Downloaded {
        version: latest.clone(),
        definitions: serde_json::from_slice(&content).map_err(MeisterError::Json)?,
    };
    save(path, &downloaded)?;
    Ok(format!(
        "Updated the definitions from {current} to {latest}."
    ))
}

fn validate(content: &[u8]) -> Result<()> {
    let defs: BuildToolDefs = serde_json::from_slice(content).map_err(MeisterError::Json)?;
    let mut names = HashSet::new();
    if defs.is_empty() || !defs.iter().all(|def| names.insert(def.name.to_lowercase())) {
        return Err(MeisterError::Fatal(
            "the downloaded definitions are empty, or have duplicated names".to_string(),
        ));
    }
    // This compiles the patterns of the definitions.
    Meister::new(defs, vec![]).map(|_| ())
}

/// Replaces the file at once, so that a failure keeps the old one.
fn save(path: &Path, downloaded: &Downloaded) -> Result<()> {
    let temp = path.with_extension("json.tmp");
    let content = serde_json::to_vec(downloaded).map_err(MeisterError::Json)?;
    std::fs::create_dir_all(path.parent().unwrap_or(Path::new(".")))
        .and_then(|_| std::fs::write(&temp, content))
        .and_then(|_| std::fs::rename(&temp, path))
        .map_err(|e| with_path(path, MeisterError::IO(e)))
}

/// Downloads by the curl command, so that btmeister does not need libraries for HTTPS.
fn download(endpoint: &str) -> Result<Vec<u8>> {
    let url = format!("{BASE_URL}/{endpoint}");
    log::info!("download {url}");
    let output = Command::new("curl")
        .args(["-fsSL", "--proto", "=https", "--max-time", "60", &url])
        .output()
        .map_err(|e| {
            MeisterError::Fatal(format!(
                "curl is required for updating the definitions: {e}"
            ))
        })?;
    if output.status.success() {
        Ok(output.stdout)
    } else {
        let message = String::from_utf8_lossy(&output.stderr);
        Err(MeisterError::Fatal(format!("{url}: {}", message.trim())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempFile(PathBuf);

    impl TempFile {
        fn new(name: &str) -> Self {
            let name = format!("btmeister-downloaded-{name}-{}", std::process::id());
            let dir = std::env::temp_dir().join(name);
            let _ = std::fs::remove_dir_all(&dir);
            TempFile(dir.join("downloaded.json"))
        }

        /// Updates from a site that has the version and the content.
        fn update(&self, version: &str, content: &str) -> Result<String> {
            update_with(&self.0, "2026-12-31", |endpoint| {
                if endpoint == "versions/" {
                    Ok(format!(r#"["{version}","2026-12-31"]"#).into_bytes())
                } else {
                    assert_eq!(format!("buildtools/{version}/"), endpoint);
                    Ok(content.as_bytes().to_vec())
                }
            })
        }

        fn version(&self) -> Option<String> {
            load_from(&self.0, "2026-12-31").unwrap().map(|d| d.version)
        }
    }

    impl Drop for TempFile {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(self.0.parent().unwrap());
        }
    }

    const DEFS: &str = r#"[{"name":"MyTool","build-files":["my"],"url":"https://example.com"}]"#;

    #[test]
    fn test_parse_version() {
        let parse = |v| parse_version(v).unwrap();
        assert!(parse("2027-01-01") > parse("2026-12-31"));
        assert!(parse("2026-12-31.2") > parse("2026-12-31"));
        assert!(parse("2026-12-31.10") > parse("2026-12-31.9"));
        for invalid in ["", "latest", "2026-12", "../../2026-12-31"] {
            assert!(parse_version(invalid).is_err(), "{invalid}");
        }
    }

    #[test]
    fn test_update() {
        let file = TempFile::new("update");
        assert_eq!(None, file.version());
        let message = file.update("2027-01-05", DEFS).unwrap();
        assert_eq!(
            "Updated the definitions from 2026-12-31 to 2027-01-05.",
            message
        );
        assert_eq!(Some("2027-01-05".to_string()), file.version());
        // The definitions are not downloaded again.
        let message = file.update("2027-01-05", "unused").unwrap();
        assert_eq!("The definitions are up to date (2027-01-05).", message);
    }

    #[test]
    fn test_not_newer_than_embedded() {
        let file = TempFile::new("embedded");
        let message = file.update("2026-12-31", "unused").unwrap();
        assert_eq!("The definitions are up to date (2026-12-31).", message);
        assert!(!file.0.exists());

        // btmeister was updated after the download.
        file.update("2027-01-05", DEFS).unwrap();
        assert!(load_from(&file.0, "2027-01-05").unwrap().is_none());
        assert!(load_from(&file.0, "2027-02-01").unwrap().is_none());
    }

    #[test]
    fn test_invalid_definitions_keep_old_file() {
        let file = TempFile::new("invalid");
        file.update("2027-01-05", DEFS).unwrap();
        let twice = format!("[{0},{0}]", &DEFS[1..DEFS.len() - 1]);
        let regex = DEFS.replace(r#""url""#, r#""contents":{"my":["("]},"url""#);
        for content in ["", "<html>", "[]", &twice, &regex] {
            assert!(file.update("2027-01-06", content).is_err(), "{content}");
            assert_eq!(Some("2027-01-05".to_string()), file.version());
        }
    }

    #[test]
    fn test_broken_file_is_error_until_update() {
        let file = TempFile::new("broken");
        file.update("2027-01-05", DEFS).unwrap();
        std::fs::write(&file.0, "{broken").unwrap();
        let Err(MeisterError::Json(e)) = load_from(&file.0, "2026-12-31") else {
            panic!("the broken file was loaded");
        };
        assert!(e.to_string().contains("downloaded.json"), "{e}");
        file.update("2027-01-05", DEFS).unwrap();
        assert_eq!(Some("2027-01-05".to_string()), file.version());
    }
}
