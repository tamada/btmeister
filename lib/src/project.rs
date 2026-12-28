//! The files around a build file, for finding the markers of the tools.
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::extractors::{read_text, Entry};
use crate::GIT_DIR;

pub(crate) enum Project {
    Directory {
        base: PathBuf,
        /// The parent directories of the base up to the top of the Git repository.
        parents: Vec<PathBuf>,
        /// The results of looking for the files. Many build files share the parent directories.
        cache: RefCell<HashMap<PathBuf, bool>>,
    },
    /// The files and their contents if they are read.
    Archive(HashMap<PathBuf, Option<String>>),
}

impl Project {
    pub(crate) fn directory(base: &Path) -> Self {
        Project::Directory {
            base: base.to_path_buf(),
            parents: parents_in_repository(base),
            cache: RefCell::new(HashMap::new()),
        }
    }

    pub(crate) fn archive(entries: Vec<Entry>) -> Self {
        let files = entries.into_iter().map(|entry| {
            let path = Path::new(&entry.name);
            let path = path.strip_prefix(".").unwrap_or(path).to_path_buf();
            (path, entry.content)
        });
        Project::Archive(files.collect())
    }

    /// Returns the directories to look for the markers of the file, from the nearest one.
    pub(crate) fn search_path(&self, file: &Path) -> Vec<PathBuf> {
        let dirs = file.ancestors().skip(1);
        match self {
            Project::Directory { base, parents, .. } => dirs
                .map(|dir| base.join(dir))
                .chain(parents.iter().cloned())
                .collect(),
            Project::Archive(_) => dirs.map(Path::to_path_buf).collect(),
        }
    }

    /// Returns true if the file exists, regardless of the ignore settings.
    pub(crate) fn is_file(&self, path: PathBuf) -> bool {
        match self {
            Project::Directory { cache, .. } => *cache
                .borrow_mut()
                .entry(path)
                .or_insert_with_key(|path| path.is_file()),
            Project::Archive(files) => files.contains_key(&path),
        }
    }

    /// Reads the file in the project. If it is not readable, the result is empty.
    pub(crate) fn read(&self, file: &Path) -> String {
        match self {
            Project::Directory { base, .. } => {
                let path = base.join(file);
                std::fs::File::open(&path)
                    .and_then(read_text)
                    .inspect_err(|e| log::warn!("{}: {e}", path.display()))
                    .unwrap_or_default()
            }
            Project::Archive(files) => files.get(file).cloned().flatten().unwrap_or_default(),
        }
    }
}

/// Returns the parent directories up to the top of the Git repository.
/// If the directory is not in a repository, or is its top, the result is empty.
fn parents_in_repository(base: &Path) -> Vec<PathBuf> {
    let Ok(base) = base.canonicalize() else {
        return vec![];
    };
    match base.ancestors().position(|dir| dir.join(GIT_DIR).exists()) {
        Some(top) => base
            .ancestors()
            .take(top + 1)
            .skip(1)
            .map(Path::to_path_buf)
            .collect(),
        None => vec![],
    }
}
