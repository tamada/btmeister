/*!
 * This is a module for the build tool definitions.
 * Meister supports the following ways for building the definitions:
 *
 * - Load from the asset file included in the library.
 * - Load from the given file.
 * - Load from the asset file and append the definitions from the other file.
 * - Load from the given file and append the definitions from the other file.
 *
 * An appended definition replaces the existing one with the same name (see [BuildToolDefs::override_with]).
 *
 * The definition file must be a JSON format file ([JSON schema](https://github.com/tamada/btmeister/blob/main/assets/buildtools.json.schema)).
 * The example of the definition file is as follows and the default definition file is [here](https://github.com/tamada/btmeister/blob/main/assets/buildtools.json).
 *
 * ```json
 * [
 *   {
 *     "name": "Fake",
 *     "build-files": ["Fakefile"],
 *     "url": "https://example.com"
 *   }
 * ]
 * ```
 *
 * If several definitions have the same build file, the optional item `markers` tells which tool the file belongs to.
 * The tool of the nearest marker is chosen, from the directory of the build file up to the project directory.
 * If the project is in a Git repository, the search continues up to its top directory.
 * If no marker is found, the names of all candidates are joined with `|`.
 *
 * ```json
 * [
 *   {
 *     "name": "Pants",
 *     "build-files": ["pants.toml", "BUILD"],
 *     "markers": ["pants.toml"],
 *     "url": "https://www.pantsbuild.org/"
 *   }
 * ]
 * ```
 *
 * The optional item `contents` has regular expressions for the contents of build files.
 * The file belongs to the tool only if one of them matches, or if a marker of the tool is found.
 * `^` and `$` match at the beginning and the end of each line.
 *
 * ```json
 * [
 *   {
 *     "name": "PDM",
 *     "build-files": ["pyproject.toml"],
 *     "markers": ["pdm.lock"],
 *     "contents": { "pyproject.toml": ["^\\[tool\\.pdm[\\].]"] },
 *     "url": "https://pdm-project.org/"
 *   }
 * ]
 * ```
 *
 * The optional item `lock-files` has the names of the files that record the versions of dependencies, such as `pdm.lock`.
 * They are detected only if [BuildToolDefs::include_lock_files] is called.
 */
use core::panic;
use std::collections::{BTreeMap, HashSet};
use std::fs::OpenOptions;
use std::io::BufReader;
use std::path::PathBuf;

use rust_embed::RustEmbed;
use serde::{Deserialize, Serialize};

use crate::{Filter, MeisterError, Result};

#[derive(RustEmbed)]
#[folder = "../assets"]
struct Asset;

/// BuildToolDef represents a build tool definition.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct BuildToolDef {
    pub name: String,
    #[serde(rename = "build-files")]
    pub build_files: Vec<String>,
    /// The names of the files that record the versions of dependencies.
    /// They are detected only if [BuildToolDefs::include_lock_files] is called.
    #[serde(default, rename = "lock-files", skip_serializing_if = "Vec::is_empty")]
    pub lock_files: Vec<String>,
    pub url: String,
    /// The names of the files that show the use of this tool in the directory and its subdirectories.
    /// They are used only if several tools share the name of a build file.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub markers: Vec<String>,
    /// The regular expressions for the contents of the build files. The keys are the file names.
    /// Such a file belongs to this tool only if one of the expressions matches a part of the file.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub contents: BTreeMap<String, Vec<String>>,
}

/// BuildToolDefs represents a collection of build tool definitions.
#[derive(Serialize, Deserialize)]
#[serde(transparent)]
pub struct BuildToolDefs {
    #[serde(flatten)]
    pub(crate) defs: Vec<BuildToolDef>,
    /// The definitions dropped by the filters.
    #[serde(skip)]
    pub(crate) others: Vec<BuildToolDef>,
    /// Whether the lock files are detected, too.
    #[serde(skip)]
    pub(crate) lock_files: bool,
}

/// Returns the version of the definitions included in the library.
/// It is the date of the last change, such as `2026-12-31`, and differs from the version of the library.
pub fn embedded_version() -> String {
    let f = Asset::get("buildtools.version").expect("fatal: no asset was included!!");
    String::from_utf8_lossy(&f.data).trim().to_string()
}

impl Default for BuildToolDefs {
    /// The `default`` function parses the defitions of the build tools from the asset file included in the library,
    /// and build an object of BuildToolDefs.
    fn default() -> Self {
        if let Some(f) = Asset::get("buildtools.json") {
            match std::str::from_utf8(f.data.as_ref()) {
                Ok(string) => match serde_json::from_str(string) {
                    Ok(defs) => defs,
                    Err(e) => panic!("json error: {}", e),
                },
                Err(e) => panic!("fatal: {}", e),
            }
        } else {
            panic!("fatal: no asset was included!!");
        }
    }
}

impl std::iter::IntoIterator for BuildToolDefs {
    type Item = BuildToolDef;
    type IntoIter = std::vec::IntoIter<Self::Item>;

    fn into_iter(self) -> Self::IntoIter {
        self.defs.into_iter()
    }
}

impl BuildToolDefs {
    /// new creates a new BuildToolDefs object from the given definitions.
    pub fn new<I, T>(defs: I) -> BuildToolDefs
    where
        I: IntoIterator<Item = T>,
        T: Into<BuildToolDef>,
    {
        BuildToolDefs {
            defs: defs.into_iter().map(Into::into).collect(),
            others: vec![],
            lock_files: false,
        }
    }

    /// include_lock_files makes the lock files detected in addition to the build files.
    /// Call this before [BuildToolDefs::filter] to use the names of the lock files in the filter.
    pub fn include_lock_files(self) -> BuildToolDefs {
        BuildToolDefs {
            lock_files: true,
            ..self
        }
    }

    /// parse parses the defitions of the build tools from the given file and build an object of BuildToolDefs.
    pub fn parse(path: PathBuf) -> Result<BuildToolDefs> {
        match OpenOptions::new().read(true).open(path) {
            Ok(file) => {
                let reader = BufReader::new(file);
                match serde_json::from_reader(reader) {
                    Ok(defs) => Ok(defs),
                    Err(e) => Err(MeisterError::Json(e)),
                }
            }
            Err(e) => Err(MeisterError::IO(e)),
        }
    }

    /// Returns the names in the filter that no definitions have. They are probably mistakes.
    pub fn unknown_names<'a>(&self, f: &'a Filter) -> Vec<&'a str> {
        let (names, is_file) = match f {
            Filter::Includes(names) | Filter::Excludes(names) => (names, false),
            Filter::IncludeFiles(names) | Filter::ExcludeFiles(names) => (names, true),
            Filter::None => return vec![],
        };
        let matches = |name: &str, def: &BuildToolDef| match is_file {
            true => is_file_of(name, def, self.lock_files),
            false => is_name_of(name, def),
        };
        names
            .iter()
            .map(String::as_str)
            .filter(|name| !self.defs.iter().any(|def| matches(name, def)))
            .collect()
    }

    /// filter selects the build tool definitions by the given filter.
    /// The other definitions are kept only to tell which tool a file belongs to.
    pub fn filter(self, f: Filter) -> BuildToolDefs {
        let lock_files = self.lock_files;
        let (defs, dropped): (Vec<_>, Vec<_>) = self
            .defs
            .into_iter()
            .partition(|def| selects(&f, def, lock_files));
        let mut others = self.others;
        others.extend(dropped);
        BuildToolDefs {
            defs,
            others,
            lock_files,
        }
    }

    /// len returns the number of the build tool definitions.
    pub fn len(&self) -> usize {
        self.defs.len()
    }

    /// iter returns an iterator of the build tool definitions.
    pub fn iter(&self) -> impl Iterator<Item = &BuildToolDef> + '_ {
        self.defs.iter()
    }

    /// is_empty returns true if the build tool definitions are empty.
    pub fn is_empty(&self) -> bool {
        self.defs.is_empty()
    }

    /// extend appends the build tool definitions of the second object to the first object.
    pub fn extend(&mut self, second: BuildToolDefs) {
        self.defs.extend(second.defs);
        self.others.extend(second.others);
    }

    /// append appends the build tool definitions of the second object to the first object.
    pub fn append(&mut self, other: &mut BuildToolDefs) {
        self.defs.append(&mut other.defs);
        self.others.append(&mut other.others);
    }

    /// override_with adds the build tool definitions of the second object before the existing ones.
    /// The existing definitions with the same names are removed. The names are compared case-insensitively.
    /// It returns an error and changes nothing if the second object has the same name twice.
    ///
    /// Use [BuildToolDefs::extend] to keep all definitions.
    pub fn override_with(&mut self, second: BuildToolDefs) -> Result<()> {
        let mut names = HashSet::new();
        let duplicated = second
            .defs
            .iter()
            .filter(|def| !names.insert(def.name.to_lowercase()))
            .map(|def| def.name.as_str())
            .collect::<Vec<_>>();
        if !duplicated.is_empty() {
            return Err(MeisterError::Fatal(format!(
                "{}: defined more than once in the additional definitions",
                duplicated.join(", ")
            )));
        }

        let is_kept = |def: &BuildToolDef| {
            let kept = !names.contains(&def.name.to_lowercase());
            if !kept {
                log::info!("{}: the definition is overridden", def.name);
            }
            kept
        };
        self.defs.retain(is_kept);
        self.others.retain(is_kept);
        self.defs.splice(0..0, second.defs);
        self.others.splice(0..0, second.others);
        Ok(())
    }
}

/// Returns true if the filter selects the definition.
fn selects(filter: &Filter, def: &BuildToolDef, lock_files: bool) -> bool {
    let has_name = |names: &[String]| names.iter().any(|name| is_name_of(name, def));
    let has_file = |names: &[String]| names.iter().any(|name| is_file_of(name, def, lock_files));
    match filter {
        Filter::Includes(names) => has_name(names),
        Filter::Excludes(names) => !has_name(names),
        Filter::IncludeFiles(names) => has_file(names),
        Filter::ExcludeFiles(names) => !has_file(names),
        Filter::None => true,
    }
}

fn is_name_of(name: &str, def: &BuildToolDef) -> bool {
    name.to_lowercase() == def.name.to_lowercase()
}

fn is_file_of(name: &str, def: &BuildToolDef, lock_files: bool) -> bool {
    let name = name.to_lowercase();
    def.files(lock_files).any(|f| f.to_lowercase() == name)
}

impl BuildToolDef {
    /// new creates a new BuildToolDef object with the given name, build files, and URL.
    pub fn new(name: String, build_files: Vec<String>, url: String) -> Self {
        BuildToolDef {
            name,
            build_files,
            lock_files: vec![],
            url,
            markers: vec![],
            contents: BTreeMap::new(),
        }
    }

    /// with_lock_files sets the lock files of this definition.
    pub fn with_lock_files(self, lock_files: Vec<String>) -> Self {
        BuildToolDef { lock_files, ..self }
    }

    /// files returns the build files, and the lock files if `lock_files` is true.
    pub fn files(&self, lock_files: bool) -> impl Iterator<Item = &String> + '_ {
        let locks = self.lock_files.iter().filter(move |_| lock_files);
        self.build_files.iter().chain(locks)
    }

    /// with_markers sets the marker files of this definition.
    pub fn with_markers(self, markers: Vec<String>) -> Self {
        BuildToolDef { markers, ..self }
    }

    /// with_contents sets the regular expressions for the contents of the build files.
    pub fn with_contents(self, contents: BTreeMap<String, Vec<String>>) -> Self {
        BuildToolDef { contents, ..self }
    }
}

/// The `construct` function creates a BuildToolDefs object from the given definition file and append file.
/// If defs is None, it reads the definition from the asset file.
/// This function supports four building definition ways.
///
/// - Load from the asset file included in the library.
///   - gives both `defs` and `append` is `None`.
/// - Load from the given file.
///   - gives `defs` is `Some` and `append` is `None`.
/// - Load from the asset file and append the definitions from the other file.
///   - gives `defs` is `None` and `append` is `Some`.
/// - Load from the given file and append the definitions from the other file.
///   - gives both `defs` and `append` is `Some`.
///
/// The definitions are appended by [BuildToolDefs::override_with].
pub fn construct(defs: Option<PathBuf>, append: Option<PathBuf>) -> Result<BuildToolDefs> {
    let def = if let Some(path) = defs {
        log::info!("load definition from {:?}", path.to_string_lossy());
        BuildToolDefs::parse(path)
    } else {
        log::info!(
            "load definition from assets (version {})",
            embedded_version()
        );
        Ok(BuildToolDefs::default())
    };
    match def {
        Err(e) => Err(e),
        Ok(mut def) => {
            if let Some(append_path) = append {
                match BuildToolDefs::parse(append_path.clone()) {
                    Ok(additional_defs) => {
                        log::info!(
                            "load additional definition from {:?}",
                            append_path.to_string_lossy()
                        );
                        def.override_with(additional_defs)?;
                        Ok(def)
                    }
                    Err(e) => Err(e),
                }
            } else {
                Ok(def)
            }
        }
    }
}

#[cfg(test)]
mod test {
    use super::*;

    fn names(defs: &BuildToolDefs) -> Vec<&str> {
        defs.iter().map(|d| d.name.as_str()).collect()
    }

    /// The version is a part of the URL of the definitions on the site.
    #[test]
    fn test_embedded_version_is_date() {
        let version = embedded_version();
        let pattern = regex::Regex::new(r"^\d{4}-\d{2}-\d{2}(\.\d+)?$").unwrap();
        assert!(pattern.is_match(&version), "{version}");
    }

    #[test]
    fn test_default_defs_have_unique_names() {
        let defs = BuildToolDefs::default();
        assert!(!defs.is_empty());
        let mut found = std::collections::HashSet::new();
        for def in defs.iter() {
            assert!(!def.name.trim().is_empty(), "empty name: {def:?}");
            assert!(
                found.insert(def.name.to_lowercase()),
                "duplicated name: {}",
                def.name
            );
        }
    }

    #[test]
    fn test_default_defs_have_build_files() {
        for def in BuildToolDefs::default().iter() {
            assert!(!def.build_files.is_empty(), "no build files: {}", def.name);
            let mut found = std::collections::HashSet::new();
            for file in def.files(true) {
                assert!(
                    !file.is_empty() && file.trim() == file,
                    "{}: invalid build file: {file:?}",
                    def.name
                );
                assert!(
                    found.insert(file),
                    "{}: duplicated build file: {file}",
                    def.name
                );
            }
        }
    }

    #[test]
    fn test_default_defs_have_valid_urls() {
        for def in BuildToolDefs::default().iter() {
            let host = def
                .url
                .strip_prefix("https://")
                .or_else(|| def.url.strip_prefix("http://"))
                .and_then(|rest| rest.split('/').next())
                .unwrap_or_default();
            assert!(
                host.contains('.') && !def.url.contains(char::is_whitespace),
                "{}: invalid url: {:?}",
                def.name,
                def.url
            );
        }
    }

    #[test]
    fn test_parse_other() {
        let r = BuildToolDefs::parse(PathBuf::from("../testdata/append_def.json"));
        assert!(r.is_ok());
        if let Ok(result) = r {
            assert_eq!(2, result.len());
            assert!(!result.is_empty());
        }
    }

    #[test]
    fn test_construct1() {
        let result = construct(None, None).unwrap();
        assert_eq!(names(&BuildToolDefs::default()), names(&result));
    }

    #[test]
    fn test_construct2() {
        let result = construct(Some(PathBuf::from("../testdata/append_def.json")), None).unwrap();
        assert_eq!(vec!["Dummy", "Fake"], names(&result));
    }

    #[test]
    fn test_construct3() {
        let result = construct(None, Some(PathBuf::from("../testdata/append_def.json"))).unwrap();
        let defaults = BuildToolDefs::default();
        let mut expected = vec!["Dummy", "Fake"];
        expected.extend(names(&defaults));
        assert_eq!(expected, names(&result));
    }

    #[test]
    fn test_new_and_extend() {
        let mut defs1 = BuildToolDefs::new(Vec::<BuildToolDef>::new());
        assert_eq!(0, defs1.len());
        assert!(defs1.is_empty());

        let defs2 = BuildToolDefs::new(vec![BuildToolDef::new(
            "Fake".to_string(),
            vec!["Fakefile".to_string()],
            "https://example.com".to_string(),
        )]);
        assert_eq!(1, defs2.len());

        defs1.extend(defs2);

        assert_eq!(1, defs1.len());
        assert!(!defs1.is_empty());
    }

    fn defs_of(items: &[(&str, &str)]) -> BuildToolDefs {
        BuildToolDefs::new(items.iter().map(|(name, file)| {
            let url = "https://example.com".to_string();
            BuildToolDef::new(name.to_string(), vec![file.to_string()], url)
        }))
    }

    #[test]
    fn test_filter_with_lock_files() {
        let defs = || defs_of(&[("Fake", "Fakefile"), ("Dummy", "Dummyfile")]);
        let with_locks = || {
            let mut defs = defs();
            defs.defs[0].lock_files = vec!["Fake.lock".to_string()];
            defs
        };
        let filter = Filter::include_files(vec!["fake.lock"]);
        assert_eq!(vec!["fake.lock"], with_locks().unknown_names(&filter));
        assert!(with_locks().filter(filter.clone()).is_empty());

        let defs = with_locks().include_lock_files();
        assert!(defs.unknown_names(&filter).is_empty());
        assert_eq!(vec!["Fake"], names(&defs.filter(filter)));

        let filter = Filter::exclude_files(vec!["Fake.lock"]);
        assert_eq!(2, with_locks().filter(filter.clone()).len());
        let defs = with_locks().include_lock_files().filter(filter);
        assert_eq!(vec!["Dummy"], names(&defs));
    }

    #[test]
    fn test_override_with() {
        let mut defs = defs_of(&[("Make", "Makefile"), ("Cargo", "Cargo.toml")]);
        defs.override_with(defs_of(&[("Fake", "Fakefile"), ("make", "my.mk")]))
            .unwrap();
        assert_eq!(vec!["Fake", "make", "Cargo"], names(&defs));
        assert_eq!(vec!["my.mk"], defs.defs[1].build_files);
    }

    #[test]
    fn test_override_with_filtered_definitions() {
        let defs = defs_of(&[("Make", "Makefile"), ("Cargo", "Cargo.toml")]);
        let mut defs = defs.filter(Filter::includes(vec!["Cargo"]));
        defs.override_with(defs_of(&[("Make", "my.mk")])).unwrap();
        assert_eq!(vec!["Make", "Cargo"], names(&defs));
        assert!(defs.others.is_empty());
    }

    #[test]
    fn test_override_with_duplicated_names() {
        let mut defs = defs_of(&[("Make", "Makefile")]);
        let second = defs_of(&[("Make", "a"), ("Fake", "b"), ("MAKE", "c")]);
        let error = defs.override_with(second).unwrap_err();
        assert!(matches!(error, MeisterError::Fatal(m) if m.starts_with("MAKE: ")));
        assert_eq!(vec!["Make"], names(&defs));
        assert_eq!(vec!["Makefile"], defs.defs[0].build_files);
    }

    #[test]
    fn test_filter_include_files() {
        let defs = BuildToolDefs::default();
        let filtered = defs.filter(Filter::include_files(vec!["Makefile", "Fake"]));
        assert_eq!(1, filtered.len());
    }

    #[test]
    fn test_unknown_names() {
        let defs = BuildToolDefs::default();
        let names = vec!["make", "Crago", "makefile", "Cargo.toml"];
        for filter in [
            Filter::includes(names.clone()),
            Filter::excludes(names.clone()),
        ] {
            let unknown = defs.unknown_names(&filter);
            assert_eq!(vec!["Crago", "makefile", "Cargo.toml"], unknown);
        }
        for filter in [
            Filter::include_files(names.clone()),
            Filter::exclude_files(names.clone()),
        ] {
            assert_eq!(vec!["make", "Crago"], defs.unknown_names(&filter));
        }
        assert!(defs.unknown_names(&Filter::None).is_empty());
    }

    #[test]
    fn test_filter_includes() {
        let defs = BuildToolDefs::default();
        let filtered = defs.filter(Filter::includes(vec![
            "Apache Ant",
            "Gradle",
            "Apache Maven",
        ]));
        assert_eq!(3, filtered.len());
    }

    #[test]
    fn test_filter_excludes() {
        let defs = BuildToolDefs::parse(PathBuf::from("../testdata/append_def.json")).unwrap();
        let filtered = defs.filter(Filter::excludes(vec!["Fake"]));
        assert_eq!(1, filtered.len());
    }

    #[test]
    fn test_filter_exclude_files() {
        let defs = BuildToolDefs::parse(PathBuf::from("../testdata/append_def.json")).unwrap();
        let filtered = defs.filter(Filter::exclude_files(vec!["Dummyfile"]));
        assert_eq!(1, filtered.len());
    }
}
