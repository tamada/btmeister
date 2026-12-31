use std::ffi::OsString;
use std::path::{Path, PathBuf};

use btmeister::defs::{self, BuildToolDefs};
use btmeister::{Filter, MeisterError, Result};

use crate::{cli, downloaded};

/// Returns the user configuration directory path for `buildtools.json`.
///
/// - On Unix (including macOS): `$XDG_CONFIG_HOME/btmeister/buildtools.json` when
///   `XDG_CONFIG_HOME` is set to an absolute path, otherwise `~/.config/btmeister/buildtools.json`
/// - On Windows: `%APPDATA%\btmeister\buildtools.json` (or `%USERPROFILE%\AppData\Roaming\btmeister\buildtools.json`)
pub(crate) fn user_defs_path() -> Option<PathBuf> {
    user_defs_path_with(cfg!(windows), |key| std::env::var_os(key))
}

fn user_defs_path_with(
    is_windows: bool,
    get_env: impl Fn(&str) -> Option<OsString>,
) -> Option<PathBuf> {
    let env_path = |key: &str| {
        get_env(key)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    let config_dir = if is_windows {
        env_path("APPDATA")
            .or_else(|| env_path("USERPROFILE").map(|home| home.join("AppData").join("Roaming")))
    } else {
        env_path("XDG_CONFIG_HOME")
            .filter(|path| path.is_absolute())
            .or_else(|| env_path("HOME").map(|home| home.join(".config")))
    };
    config_dir.map(|dir| dir.join("btmeister").join("buildtools.json"))
}

pub(crate) fn with_path(path: &Path, err: MeisterError) -> MeisterError {
    let prefix = path.display();
    match err {
        MeisterError::IO(e) => {
            MeisterError::IO(std::io::Error::new(e.kind(), format!("{prefix}: {e}")))
        }
        MeisterError::Json(e) => {
            MeisterError::Json(serde::de::Error::custom(format!("{prefix}: {e}")))
        }
        MeisterError::Fatal(m) => MeisterError::Fatal(format!("{prefix}: {m}")),
        other => other,
    }
}

fn override_from_file(
    defs: &mut BuildToolDefs,
    path: &Path,
    kind: &str,
    ignore_missing: bool,
) -> Result<()> {
    match BuildToolDefs::parse(path.to_path_buf()) {
        Ok(additional_defs) => {
            log::info!("load {kind} definition from {:?}", path.to_string_lossy());
            defs.override_with(additional_defs)
                .map_err(|e| with_path(path, e))
        }
        Err(MeisterError::IO(e)) if ignore_missing && e.kind() == std::io::ErrorKind::NotFound => {
            log::debug!(
                "{kind} definition file {:?} not found",
                path.to_string_lossy()
            );
            Ok(())
        }
        Err(e) => Err(with_path(path, e)),
    }
}

pub fn construct(opts: cli::DefOpts) -> Result<BuildToolDefs> {
    let custom_defs = opts.definition.is_some();
    let mut defs = match opts.definition {
        Some(path) => defs::construct(Some(path.clone()), None).map_err(|e| with_path(&path, e))?,
        None if opts.no_user_defs => defs::construct(None, None)?,
        None => match downloaded::load()? {
            Some(downloaded) => downloaded.definitions,
            None => defs::construct(None, None)?,
        },
    };
    if !custom_defs && !opts.no_user_defs {
        if let Some(user_path) = user_defs_path() {
            override_from_file(&mut defs, &user_path, "user", true)?;
        }
    }
    if let Some(append_path) = opts.append_defs {
        override_from_file(&mut defs, &append_path, "additional", false)?;
    }
    if opts.lock_files {
        defs = defs.include_lock_files();
    }
    let filter = opts.filter.build_filter()?;
    for name in defs.unknown_names(&filter) {
        log::warn!("{name}: no definitions have this name, given to the filter option");
    }
    if let Filter::Includes(names) | Filter::IncludeFiles(names) = &filter {
        if names.is_empty() {
            log::warn!("no names are given to the filter option, so nothing is reported");
        }
    }
    if filter == Filter::None {
        Ok(defs)
    } else {
        Ok(defs.filter(filter))
    }
}

impl cli::FilterOpts {
    fn build_filter(self) -> Result<Filter> {
        match (
            self.includes,
            self.excludes,
            self.include_files,
            self.exclude_files,
        ) {
            (Some(v), _, _, _) => parse_item(v).map(Filter::Includes),
            (_, Some(v), _, _) => parse_item(v).map(Filter::Excludes),
            (_, _, Some(v), _) => parse_item(v).map(Filter::IncludeFiles),
            (_, _, _, Some(v)) => parse_item(v).map(Filter::ExcludeFiles),
            (None, None, None, None) => Ok(Filter::None),
        }
    }
}

fn parse_item(item: String) -> Result<Vec<String>> {
    if let Some(filename) = item.strip_prefix('@') {
        cli::read_items_from_file(filename)
    } else {
        Ok(item
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env_lookup<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<OsString> + 'a {
        move |key| {
            pairs
                .iter()
                .find(|(k, _)| *k == key)
                .map(|(_, v)| OsString::from(v))
        }
    }

    #[cfg(not(windows))]
    #[test]
    fn test_user_defs_path_unix() {
        let path = user_defs_path_with(false, env_lookup(&[("HOME", "/home/alice")]));
        assert_eq!(
            Some(PathBuf::from(
                "/home/alice/.config/btmeister/buildtools.json"
            )),
            path
        );

        let path = user_defs_path_with(
            false,
            env_lookup(&[("HOME", "/home/alice"), ("XDG_CONFIG_HOME", "/tmp/xdg")]),
        );
        assert_eq!(
            Some(PathBuf::from("/tmp/xdg/btmeister/buildtools.json")),
            path
        );

        let path = user_defs_path_with(
            false,
            env_lookup(&[("HOME", "/home/alice"), ("XDG_CONFIG_HOME", "")]),
        );
        assert_eq!(
            Some(PathBuf::from(
                "/home/alice/.config/btmeister/buildtools.json"
            )),
            path
        );

        let path = user_defs_path_with(
            false,
            env_lookup(&[("HOME", "/home/alice"), ("XDG_CONFIG_HOME", "relative/xdg")]),
        );
        assert_eq!(
            Some(PathBuf::from(
                "/home/alice/.config/btmeister/buildtools.json"
            )),
            path
        );

        assert_eq!(
            None,
            user_defs_path_with(false, env_lookup(&[("XDG_CONFIG_HOME", "relative/xdg")]))
        );
        assert_eq!(None, user_defs_path_with(false, env_lookup(&[])));
    }

    #[test]
    fn test_user_defs_path_windows() {
        let path = user_defs_path_with(
            true,
            env_lookup(&[("APPDATA", "/Users/alice/AppData/Roaming")]),
        );
        assert_eq!(
            Some(
                PathBuf::from("/Users/alice/AppData/Roaming")
                    .join("btmeister")
                    .join("buildtools.json")
            ),
            path
        );

        let path = user_defs_path_with(
            true,
            env_lookup(&[("APPDATA", ""), ("USERPROFILE", "/Users/alice")]),
        );
        assert_eq!(
            Some(
                PathBuf::from("/Users/alice")
                    .join("AppData")
                    .join("Roaming")
                    .join("btmeister")
                    .join("buildtools.json")
            ),
            path
        );

        assert_eq!(None, user_defs_path_with(true, env_lookup(&[])));
    }
}
