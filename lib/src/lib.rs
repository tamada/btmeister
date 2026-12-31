/*!
 * BtMeister aims to detect the build tools in the specified directory.
 * For this, the following steps should be performed:
 *
 * At first, read the build tool definitions from the specified file or
 * the default definitions, and build an instance of [BuildToolDefs].
 *
 * Next, build an object of [Meister] with the definitions and
 * directory traversing options (`its`: ignore types).
 * If the its is empty vector, the default value [IgnoreType::Default] will be used.
 *
 * Finally, detect the build tools in the specified directory and print the result.
 *
 * ```
 * // The first step
 * let defs = btmeister::defs::BuildToolDefs::default();
 * // or specifying the definition file.
 * // let defs_result = btmeister::defs::BuildToolDefs::parse(std::path::PathBuf::from("buildtools.json"));
 *
 * // The second step
 * let meister = btmeister::Meister::new(defs, vec![]);
 *
 * // The third step
 * let meister = btmeister::Meister::default();
 * match meister.find(std::path::PathBuf::from("../testdata/hello")) {
 *     Ok(r) => {
 *        println!("project: {}", r.base.display());
 *        for bt in r.tools {
 *            println!("  {}: {}", bt.def.name, bt.path.display());
 *         }
 *     },
 *     Err(e) => panic!("error: {:?}", e),
 * }
 *  ```
 */
pub mod defs;
mod extractors;
mod project;

use clap::ValueEnum;
use path_matchers::{glob, PathMatcher};
use regex::{RegexSet, RegexSetBuilder};
use serde_json::Error as JsonError;
use std::collections::HashMap;
use std::fmt::{Display, Formatter};
use std::path::{Path, PathBuf};

use defs::{BuildToolDef, BuildToolDefs};
use project::Project;

/// MeisterError represents an error of the project.
#[derive(Debug)]
pub enum MeisterError {
    /// arrays of [MeisterError].
    Array(Vec<MeisterError>),
    /// Fatal error.
    Fatal(String),
    /// IO error.
    IO(std::io::Error),
    /// JSON error.
    Json(JsonError),
    /// NotImplemented error.
    NotImplemented,
    /// specified directories or files is not a project.
    NotProject(String),
    /// if no project was specified.
    NoProjectSpecified(),
    /// The given project does not exist.
    ProjectNotFound(PathBuf),
    /// the given archive file was not supported.
    UnsupportedArchiveFormat(String),
    /// warning message.
    Warning(String),
}

#[derive(Debug, ValueEnum, PartialEq, Eq, Clone)]
pub enum LogLevel {
    ERROR,
    WARN,
    INFO,
    DEBUG,
    TRACE,
}

impl Display for LogLevel {
    fn fmt(&self, f: &mut Formatter) -> std::fmt::Result {
        write!(
            f,
            "{}",
            match self {
                LogLevel::ERROR => "error",
                LogLevel::WARN => "warn",
                LogLevel::INFO => "info",
                LogLevel::DEBUG => "debug",
                LogLevel::TRACE => "trace",
            }
        )
    }
}

/// IgnoreType represents the type of traversing options for [Meister].
#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, ValueEnum, Debug, Hash)]
pub enum IgnoreType {
    /// [IgnoreType::Ignore], [IgnoreType::GitIgnore], [IgnoreType::GitGlobal], and [IgnoreType::GitExclude].
    /// All of the ignore types are enabled.
    Default,
    /// ignore hidden file.
    Hidden,
    /// ignore respecting `.ignore` file.
    Ignore,
    /// ignore respecting `.gitignore` file.
    GitIgnore,
    /// ignore respecting global git ignore file.
    GitGlobal,
    /// ignore respecting `.git/info/exclude` file.
    GitExclude,
}

impl Display for IgnoreType {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}",
            match self {
                IgnoreType::Default => "default",
                IgnoreType::Hidden => "hidden",
                IgnoreType::Ignore => "ignore",
                IgnoreType::GitIgnore => "gitignore",
                IgnoreType::GitGlobal => "gitglobal",
                IgnoreType::GitExclude => "gitexclude",
            }
        )
    }
}

pub fn is_supported_archive_format<P: AsRef<Path>>(arg: P) -> bool {
    let arg = arg.as_ref();
    let name = arg.to_string_lossy().to_lowercase();
    for (_, ext) in extractors::exts().iter() {
        if name.ends_with(ext) {
            return true;
        }
    }
    false
}

/// The directory for the data of git. The files in it are never build files.
const GIT_DIR: &str = ".git";

/// a result of the project.
pub type Result<T> = std::result::Result<T, MeisterError>;

/// BuildTools represents a result of the `Meister::find` method.
/// This object contains the project directory and the detected files of build tools.
#[derive(Clone, Debug)]
pub struct BuildTools {
    /// The base directory of the project.
    pub base: PathBuf,
    /// The detected files of build tools.
    pub tools: Vec<BuildTool>,
    /// The messages about the parts of the project that could not be searched.
    /// If this is not empty, some build files may be missing in `tools`.
    pub warnings: Vec<String>,
}

/// BuildTool represents a detected file for build tool.
#[derive(Clone, Debug)]
pub struct BuildTool {
    /// path of the detected file.
    pub path: PathBuf,
    /// the build tool definition corresponding to the detected file.
    /// If several tools share the name of the file, and which of them uses it is unknown,
    /// its name is the names of the candidates joined with `|`, and its URL is empty.
    pub def: BuildToolDef,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Filter {
    Includes(Vec<String>),
    Excludes(Vec<String>),
    IncludeFiles(Vec<String>),
    ExcludeFiles(Vec<String>),
    None,
}

impl Filter {
    pub fn includes<S: AsRef<str>>(names: Vec<S>) -> Self {
        Filter::Includes(names.into_iter().map(|s| s.as_ref().to_string()).collect())
    }

    pub fn excludes<S: AsRef<str>>(names: Vec<S>) -> Self {
        Filter::Excludes(names.into_iter().map(|s| s.as_ref().to_string()).collect())
    }

    pub fn include_files<S: AsRef<str>>(names: Vec<S>) -> Self {
        Filter::IncludeFiles(names.into_iter().map(|s| s.as_ref().to_string()).collect())
    }

    pub fn exclude_files<S: AsRef<str>>(names: Vec<S>) -> Self {
        Filter::ExcludeFiles(names.into_iter().map(|s| s.as_ref().to_string()).collect())
    }
}

trait Matcher {
    fn matches(&self, p: &Path) -> bool;
}

impl BuildTools {
    /// path_of returns the relative path of the detected file from the project path.
    pub fn path_of(&self, index: usize) -> Result<String> {
        if let Some(bt) = self.tools.get(index) {
            if let Ok(p) = bt.path.strip_prefix(self.base.clone()) {
                Ok(p.display().to_string())
            } else {
                Ok(bt.path.display().to_string())
            }
        } else {
            Err(MeisterError::Fatal(format!("index {index} out of range")))
        }
    }
}

/// Meister is a object for detecting the build tools in the specified directory.
/// This object contains the definitions of the build tools.
/// In use of user own build tool definitions, use `Meister::new` method for building the object.
pub struct Meister {
    tools: Vec<Tool>,
    /// the directories not to be searched.
    skips: SkipDirs,
    /// the tools not to be reported, used only for finding the tool of a shared file.
    others: Vec<Tool>,
    its: Vec<IgnoreType>,
}

/// A build tool definition and the objects built from it.
struct Tool {
    def: BuildToolDef,
    matcher: MultipleMatcher,
    /// The conditions for the contents of the files. The keys are the file names.
    contents: HashMap<String, RegexSet>,
}

impl Default for Meister {
    /// default creates a Meister object with the default build tool definitions.
    fn default() -> Self {
        let r = BuildToolDefs::default();
        Meister::new(r, vec![IgnoreType::Default]).unwrap()
    }
}

impl Meister {
    /// new creates a Meister object with the specified build tool definitions and ignore types.
    /// If `its` was the empty, the default value ([IgnoreType::Default]) will be used.
    pub fn new(defs: BuildToolDefs, its: Vec<IgnoreType>) -> Result<Self> {
        Meister::new_with_excludes(defs, its, vec![])
    }

    /// creates a instance of Meister object with the specified build tool definitions, ignore types, and directories to skip.
    /// `skips` has the names of the directories, such as `vendor`, or the paths, such as `third_party/lib`.
    /// The directories are skipped at any depth in the project. Partial names do not match.
    /// If `its` was the empty, the default value ([IgnoreType::Default]) will be used.
    pub fn new_with_excludes(
        defs: BuildToolDefs,
        its: Vec<IgnoreType>,
        skips: Vec<String>,
    ) -> Result<Self> {
        let its2 = if its.is_empty() {
            vec![IgnoreType::Default]
        } else {
            its
        };
        let others = defs
            .others
            .into_iter()
            .filter(|def| !def.markers.is_empty() || !def.contents.is_empty())
            .collect::<Vec<_>>();
        Ok(Self {
            tools: build_tools(defs.defs, defs.lock_files)?,
            others: build_tools(others, defs.lock_files)?,
            skips: SkipDirs::new(skips),
            its: its2,
        })
    }

    /// find detects the build tools in the specified directory.
    /// If a part of the directory is not readable, the result has the build tools in the other parts,
    /// and the messages in [BuildTools::warnings].
    pub fn find(&self, base: PathBuf) -> Result<BuildTools> {
        if base.is_file() {
            if is_supported_archive_format(&base) {
                self.find_archive(base)
            } else {
                Err(MeisterError::UnsupportedArchiveFormat(
                    base.display().to_string(),
                ))
            }
        } else {
            self.find_directory(base)
        }
    }

    /// Returns true if some definitions have a condition for the contents of the file.
    fn needs_content(&self, path: &str) -> bool {
        let name = path.rsplit('/').next().unwrap_or(path);
        self.tools
            .iter()
            .chain(&self.others)
            .any(|tool| tool.contents.contains_key(name))
    }

    fn find_archive(&self, base: PathBuf) -> Result<BuildTools> {
        let mut tools = vec![];
        match extractors::read_entries(base.clone(), &|name| self.needs_content(name)) {
            Err(e) => Err(e),
            Ok(entries) => {
                let names = entries.iter().map(|e| e.name.clone()).collect::<Vec<_>>();
                let project = Project::archive(entries);
                let entries = names.iter().map(Path::new).collect::<Vec<_>>();
                let root = find_archive_root(&entries);
                for entry in entries {
                    if entry.iter().any(|name| name == GIT_DIR) {
                        continue;
                    }
                    if let Some(name) = entry.file_name() {
                        if is_macos_specific_file(&name.to_string_lossy()) {
                            continue;
                        }
                    }
                    let path = entry.strip_prefix(".").unwrap_or(entry);
                    // The top-level directory is the project itself, so its name does not matter.
                    let in_project = root.and_then(|root| path.strip_prefix(root).ok());
                    let dir = in_project.unwrap_or(path).parent();
                    if dir.is_some_and(|dir| self.skips.contains(dir)) {
                        continue;
                    }
                    // Fall back on the whole path, because the root may be a part of a build file,
                    // for example, in an archive only of ".github".
                    let mut found = in_project
                        .map(|name| self.find_defs(name, path, &project))
                        .unwrap_or_default();
                    if found.is_empty() {
                        found = self.find_defs(path, path, &project);
                    }
                    tools.extend(found.into_iter().map(|def| BuildTool {
                        path: entry.to_path_buf(),
                        def,
                    }));
                }
                Ok(BuildTools {
                    base,
                    tools,
                    warnings: vec![],
                })
            }
        }
    }

    /// Finds the definitions of the tools that use the file.
    /// `path` is matched with the definitions, and `location` is the path of the file in `project`.
    fn find_defs(&self, path: &Path, location: &Path, project: &Project) -> Vec<BuildToolDef> {
        log::trace!("find_defs: {}", path.display());
        let mut candidates = matched_tools(&self.tools, path);
        // The first one is used if the same tool is defined twice.
        let mut names = std::collections::HashSet::new();
        candidates.retain(|tool| names.insert(tool.def.name.as_str()));
        if candidates.is_empty() {
            return vec![];
        }
        // The other tools are not reported, but the file may belong to them.
        let others = matched_tools(&self.others, path);
        let all = || candidates.iter().chain(&others).copied();

        let file_name = path
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_default();
        let has_condition = all().any(|tool| tool.contents.contains_key(&file_name));
        if candidates.len() + others.len() > 1 || has_condition {
            let text = if has_condition {
                project.read(location)
            } else {
                String::new()
            };
            for (depth, dir) in project.search_path(location).iter().enumerate() {
                let is_used = |tool: &&Tool| {
                    let matches = |regex: &RegexSet| regex.is_match(&text);
                    let markers = &tool.def.markers;
                    (depth == 0 && tool.contents.get(&file_name).is_some_and(matches))
                        || markers.iter().any(|m| project.is_file(dir.join(m)))
                };
                if all().any(|tool| is_used(&tool)) {
                    let used = candidates.iter().filter(|tool| is_used(tool));
                    return used.map(|tool| tool.def.clone()).collect();
                }
            }
        }

        // Without any evidence, the tools with a condition are not used.
        candidates.retain(|tool| !tool.contents.contains_key(&file_name));
        match candidates.as_slice() {
            [] => vec![],
            [tool] => vec![tool.def.clone()],
            _ => {
                let names = candidates.iter().map(|tool| tool.def.name.as_str());
                let name = names.collect::<Vec<_>>().join("|");
                vec![BuildToolDef::new(name, vec![file_name], String::new())]
            }
        }
    }

    fn find_directory(&self, base: PathBuf) -> Result<BuildTools> {
        let mut result = vec![];
        let mut warnings = vec![];
        let walker = build_walker(base.clone(), &self.its, &self.skips);
        let project = Project::directory(&base);
        for entry in walker {
            match entry {
                Ok(entry) => {
                    if !is_file(&entry) {
                        continue;
                    }
                    let target_path = entry.path();
                    let target = match target_path.strip_prefix(&base) {
                        Ok(p) => p,
                        Err(_) => target_path,
                    };
                    let found = self.find_defs(target, target, &project);
                    result.extend(found.into_iter().map(|def| BuildTool {
                        path: target.to_path_buf(),
                        def,
                    }));
                }
                // The project itself is not readable.
                Err(e) if e.depth() == Some(0) => {
                    return Err(MeisterError::Warning(format!("walking: {e}")))
                }
                Err(e) => warnings.push(format!("walking: {e}")),
            }
        }
        Ok(BuildTools {
            base,
            tools: result,
            warnings,
        })
    }
}

fn is_macos_specific_file(file_name: &str) -> bool {
    file_name == "__MACOSX" || file_name.starts_with("._")
}

/// Returns the top-level directory of the archive if it contains all entries.
/// Archives usually have such a directory, which corresponds to the project directory.
fn find_archive_root<'a>(entries: &[&'a Path]) -> Option<&'a Path> {
    let mut root = None;
    for entry in entries {
        let path = entry.strip_prefix(".").unwrap_or(entry);
        let mut names = path.iter();
        let top = names.next()?;
        // macOS adds these entries for the attributes of the files.
        if is_macos_specific_file(&top.to_string_lossy()) {
            continue;
        }
        // A file at the top level, or the second top-level directory.
        if names.next().is_none() || root.is_some_and(|root| root != top) {
            return None;
        }
        root = Some(top);
    }
    root.map(Path::new)
}

fn matched_tools<'a>(tools: &'a [Tool], path: &Path) -> Vec<&'a Tool> {
    tools
        .iter()
        .filter(|tool| tool.matcher.matches(path))
        .collect()
}

/// Returns true if the entry is a file or a symbolic link to a file.
fn is_file(entry: &ignore::DirEntry) -> bool {
    match entry.file_type() {
        Some(t) if t.is_symlink() => entry.path().is_file(),
        Some(t) => t.is_file(),
        None => false,
    }
}

fn build_walker(base: PathBuf, its: &[IgnoreType], skips: &SkipDirs) -> ignore::Walk {
    let skips = skips.clone();
    let project = base.clone();
    let its = normalize_ignore_types(its);
    log::info!(
        "ignore types: {}",
        its.iter()
            .map(|x| x.to_string())
            .collect::<Vec<String>>()
            .join(", ")
    );
    ignore::WalkBuilder::new(base)
        .hidden(its.contains(&IgnoreType::Hidden))
        .git_ignore(its.contains(&IgnoreType::GitIgnore))
        .git_global(its.contains(&IgnoreType::GitGlobal))
        .git_exclude(its.contains(&IgnoreType::GitExclude))
        .ignore(its.contains(&IgnoreType::Ignore))
        // Search it only if it is given as the project itself (depth 0).
        .filter_entry(move |entry| {
            let path = entry.path();
            let is_skipped = || {
                entry.file_type().is_some_and(|t| t.is_dir())
                    && skips.contains(path.strip_prefix(&project).unwrap_or(path))
            };
            entry.depth() == 0 || (entry.file_name() != GIT_DIR && !is_skipped())
        })
        .build()
}

fn normalize_ignore_types(its: &[IgnoreType]) -> Vec<IgnoreType> {
    let mut set = std::collections::HashSet::new();
    for &it in its {
        match it {
            IgnoreType::Default => {
                set.insert(IgnoreType::Ignore);
                set.insert(IgnoreType::GitIgnore);
                set.insert(IgnoreType::GitGlobal);
                set.insert(IgnoreType::GitExclude);
            }
            _ => {
                set.insert(it);
            }
        }
    }
    set.into_iter().collect::<Vec<IgnoreType>>()
}

fn build_matcher_impl(filename: String) -> Result<Box<dyn Matcher>> {
    if filename.contains("/") || filename.contains("*") {
        match PathGlobMatcher::new(filename) {
            Ok(p) => Ok(Box::new(p) as Box<dyn Matcher>),
            Err(e) => Err(e),
        }
    } else {
        Ok(Box::new(FileNameMatcher::new(filename)) as Box<dyn Matcher>)
    }
}

fn build_matcher(def: &BuildToolDef, lock_files: bool) -> Result<MultipleMatcher> {
    let mut matchers = vec![];
    let mut errs = vec![];
    for file in def.files(lock_files) {
        match build_matcher_impl(file.clone()) {
            Ok(m) => matchers.push(m),
            Err(e) => errs.push(e),
        }
    }
    if errs.is_empty() {
        Ok(MultipleMatcher { matchers })
    } else {
        Err(MeisterError::Array(errs))
    }
}

/// The directories to skip in searching build files.
#[derive(Clone)]
struct SkipDirs {
    dirs: Vec<PathBuf>,
}

impl SkipDirs {
    fn new(dirs: Vec<String>) -> Self {
        let dirs = dirs
            .iter()
            // Remove "." at the beginning, and separators at the end.
            .map(|dir| {
                let dir = Path::new(dir.trim());
                dir.strip_prefix(".").unwrap_or(dir).components().collect()
            })
            // An empty path would match all directories.
            .filter(|dir: &PathBuf| !dir.as_os_str().is_empty())
            .collect();
        SkipDirs { dirs }
    }

    /// Returns true if the directory, or one of its parents, should be skipped.
    /// `dir` is the relative path from the project.
    fn contains(&self, dir: &Path) -> bool {
        self.dirs
            .iter()
            .any(|skip| dir.ancestors().any(|parent| parent.ends_with(skip)))
    }
}

fn build_contents(def: &BuildToolDef) -> Result<HashMap<String, RegexSet>> {
    let build = |(file, patterns): (&String, &Vec<String>)| {
        RegexSetBuilder::new(patterns)
            .multi_line(true)
            .crlf(true)
            .build()
            .map(|regex| (file.clone(), regex))
            .map_err(|e| MeisterError::Fatal(format!("{}: contents of {file}: {e}", def.name)))
    };
    def.contents.iter().map(build).collect()
}

fn build_tools(defs: Vec<BuildToolDef>, lock_files: bool) -> Result<Vec<Tool>> {
    let mut result = vec![];
    let mut errs = vec![];
    for def in defs {
        match (build_matcher(&def, lock_files), build_contents(&def)) {
            (Ok(matcher), Ok(contents)) => result.push(Tool {
                def,
                matcher,
                contents,
            }),
            (matcher, contents) => errs.extend(matcher.err().into_iter().chain(contents.err())),
        }
    }
    if errs.is_empty() {
        Ok(result)
    } else {
        Err(MeisterError::Array(errs))
    }
}

struct MultipleMatcher {
    matchers: Vec<Box<dyn Matcher>>,
}

struct FileNameMatcher {
    name: String,
}
struct PathGlobMatcher {
    pattern: Box<dyn PathMatcher>,
}

impl Matcher for MultipleMatcher {
    fn matches(&self, p: &Path) -> bool {
        self.matchers.iter().any(|m| m.matches(p))
    }
}

impl Matcher for FileNameMatcher {
    fn matches(&self, p: &Path) -> bool {
        if let Some(filename) = p.file_name() {
            if let Some(name) = filename.to_str() {
                return name == self.name;
            }
        }
        false
    }
}

impl Matcher for PathGlobMatcher {
    fn matches(&self, p: &Path) -> bool {
        log::debug!(
            "PathGlobMatcher: {} {}",
            p.display(),
            self.pattern.matches(p)
        );
        self.pattern.matches(p)
    }
}

impl FileNameMatcher {
    pub fn new<P: AsRef<str>>(name: P) -> Self {
        FileNameMatcher {
            name: name.as_ref().to_string(),
        }
    }
}

impl PathGlobMatcher {
    pub fn new<P: AsRef<str>>(pattern: P) -> Result<Self> {
        match glob(pattern.as_ref()) {
            Ok(g) => Ok(PathGlobMatcher {
                pattern: Box::new(g),
            }),
            Err(e) => Err(MeisterError::Fatal(e.to_string())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::defs::BuildToolDef;
    use std::path::PathBuf;

    #[test]
    fn test_build_walker() {
        let meister = Meister::default();
        let r = meister
            .find(PathBuf::from("../testdata/fibonacci"))
            .unwrap();
        assert!(r.tools.iter().all(|t| t.def.name == "Gradle"));
        let mut paths = (0..r.tools.len())
            .map(|i| r.path_of(i).unwrap())
            .collect::<Vec<_>>();
        paths.sort();
        assert_eq!(vec!["build.gradle", "settings.gradle"], paths);
    }

    #[test]
    fn test_archive_file() {
        let meister = Meister::default();
        let r = meister.find(PathBuf::from("../testdata/hello.tar"));
        assert!(r.is_ok());
        if let Ok(r) = r {
            assert_eq!(1, r.tools.len());
            assert_eq!("Cargo", r.tools[0].def.name);
            if let Ok(p) = r.path_of(0) {
                assert_eq!("hello/Cargo.toml".to_string(), p);
            }
        }
    }

    /// Creates a new directory for a test, and removes it at the end of the test.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("btmeister-{name}-{}", std::process::id()));
            std::fs::create_dir(&dir).unwrap();
            TempDir(dir)
        }

        fn write(&self, path: &str) {
            let path = self.0.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "").unwrap();
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn found_paths(base: PathBuf) -> Vec<String> {
        let r = Meister::default().find(base).unwrap();
        let mut paths = r
            .tools
            .iter()
            .map(|t| t.path.to_string_lossy().replace('\\', "/"))
            .collect::<Vec<_>>();
        paths.sort();
        paths
    }

    #[test]
    fn test_find_only_files_outside_git() {
        let dir = TempDir::new("find");
        dir.write("Cargo.toml");
        dir.write("Makefile/readme.txt");
        dir.write("sub/Makefile");
        dir.write(".github/workflows/test.yml");
        dir.write(".git/refs/heads/Makefile");
        dir.write("sub/.git/Rakefile");
        assert_eq!(
            vec![".github/workflows/test.yml", "Cargo.toml", "sub/Makefile"],
            found_paths(dir.0.clone())
        );
        assert_eq!(vec!["refs/heads/Makefile"], found_paths(dir.0.join(".git")));
    }

    #[cfg(unix)]
    #[test]
    fn test_unreadable_directory() {
        use std::os::unix::fs::PermissionsExt;
        let dir = TempDir::new("unreadable");
        dir.write("Makefile");
        dir.write("secret/Rakefile");
        dir.write("sub/Cargo.toml");
        let chmod = |path: &Path, mode| {
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap()
        };
        let secret = dir.0.join("secret");
        chmod(&secret, 0o000);
        // The super user can read any directory.
        let readable = std::fs::read_dir(&secret).is_ok();
        let part = Meister::default().find(dir.0.clone());
        let whole = Meister::default().find(secret.clone());
        chmod(&secret, 0o755);
        if readable {
            return;
        }

        let part = part.unwrap();
        let mut paths = part.tools.iter().map(|t| &t.path).collect::<Vec<_>>();
        paths.sort();
        assert_eq!(
            vec![Path::new("Makefile"), Path::new("sub/Cargo.toml")],
            paths
        );
        assert_eq!(1, part.warnings.len());
        assert!(part.warnings[0].contains("secret"), "{:?}", part.warnings);
        assert!(whole.is_err());
    }

    #[cfg(unix)]
    #[test]
    fn test_find_symbolic_links() {
        use std::os::unix::fs::symlink;
        let dir = TempDir::new("symlink");
        dir.write("dir/file.txt");
        symlink("dir/file.txt", dir.0.join("Makefile")).unwrap();
        symlink("dir", dir.0.join("BUILD")).unwrap();
        symlink("nowhere", dir.0.join("Rakefile")).unwrap();
        assert_eq!(vec!["Makefile"], found_paths(dir.0.clone()));
    }

    fn write_tar(archive: &Path, entries: &[&str]) {
        let mut builder = tar::Builder::new(std::fs::File::create(archive).unwrap());
        for path in entries {
            let mut header = tar::Header::new_gnu();
            header.set_size(0);
            builder
                .append_data(&mut header, path, std::io::empty())
                .unwrap();
        }
        builder.into_inner().unwrap();
    }

    /// Finds the build files in a tar file with the given entries.
    fn found_paths_in_tar(name: &str, entries: &[&str]) -> Vec<String> {
        let dir = TempDir::new(name);
        let archive = dir.0.join("test.tar");
        write_tar(&archive, entries);
        found_paths(archive)
    }

    #[test]
    fn test_find_archive_skips_apple_double() {
        let entries = [
            "p/._a.bzl",
            "p/a.bzl",
            "p/.github/workflows/._b.yml",
            "p/.github/workflows/b.yml",
        ];
        assert_eq!(
            vec!["p/.github/workflows/b.yml", "p/a.bzl"],
            found_paths_in_tar("tar-apple-double", &entries)
        );
    }

    #[test]
    fn test_find_archive_skips_git() {
        let entries = ["p/Cargo.toml", "p/.git/refs/heads/Makefile"];
        assert_eq!(
            vec!["p/Cargo.toml"],
            found_paths_in_tar("tar-git", &entries)
        );
    }

    #[test]
    fn test_find_path_patterns_in_archive() {
        // under the common top-level directory
        let entries = ["p/.github/workflows/a.yml", "p/sub/.github/workflows/b.yml"];
        assert_eq!(entries[..1], found_paths_in_tar("tar-top", &entries));
        // without the common directory
        let entries = [".github/workflows/a.yml", "src/main.rs"];
        assert_eq!(entries[..1], found_paths_in_tar("tar-flat", &entries));
        // the common directory is a part of the pattern
        let entries = [".github/workflows/a.yml"];
        assert_eq!(entries[..], found_paths_in_tar("tar-only", &entries));
    }

    #[test]
    fn test_find_archive_root() {
        fn root<'a>(entries: &[&'a str]) -> Option<&'a str> {
            let paths = entries.iter().map(|e| Path::new(*e)).collect::<Vec<_>>();
            find_archive_root(&paths).map(|p| p.to_str().unwrap())
        }
        assert_eq!(Some("p"), root(&["p/a", "p/b/c"]));
        assert_eq!(Some("p"), root(&["./p/a", "./p/b"]));
        assert_eq!(Some("p"), root(&["p/a", "__MACOSX/p/._a", "._p"]));
        assert_eq!(None, root(&["p/a", "q/b"]));
        assert_eq!(None, root(&["p/a", "b"]));
        assert_eq!(None, root(&[]));
    }

    #[test]
    fn test_default_file_names() {
        let meister = Meister::default();
        let project = Project::archive(vec![]);
        for (path, expected) in [
            ("makefile", Some("Make")),
            ("GNUmakefile", Some("Make")),
            ("justfile", Some("just")),
            (".justfile", Some("just")),
            ("magefile.go", Some("Mage")),
            ("magefiles/build.go", Some("Mage")),
            ("Magefile", None),
            (".mise.toml", Some("mise")),
            (".config/mise/config.toml", Some("mise")),
            ("settings.gradle.kts", Some("Gradle")),
            ("Containerfile", Some("Docker")),
            ("webpack.config.ts", Some("Webpack")),
            ("rollup.config.ts", Some("rollup.js")),
            ("pnpm-workspace.yaml", Some("pnpm")),
            (".yarnrc.yml", Some("Yarn")),
            ("uv.toml", Some("uv")),
            ("flake.nix", Some("Nix")),
            // Lock files are not build files.
            ("pnpm-lock.yaml", None),
            ("yarn.lock", None),
            ("uv.lock", None),
        ] {
            let found = meister.find_defs(Path::new(path), Path::new(path), &project);
            let found = found.iter().map(|def| def.name.as_str());
            assert_eq!(
                Vec::from_iter(expected),
                found.collect::<Vec<_>>(),
                "{path}"
            );
        }
    }

    /// Returns the pairs of the path and the tool name for the files named `BUILD`.
    fn tools_of_build(meister: &Meister, base: PathBuf) -> Vec<(String, String)> {
        let mut result = meister
            .find(base)
            .unwrap()
            .tools
            .iter()
            .map(|t| {
                (
                    t.path.to_string_lossy().replace('\\', "/"),
                    t.def.name.clone(),
                )
            })
            .filter(|(path, _)| path.ends_with("BUILD"))
            .collect::<Vec<_>>();
        result.sort();
        result
    }

    fn pairs(items: &[(&str, &str)]) -> Vec<(String, String)> {
        items
            .iter()
            .map(|(path, name)| (path.to_string(), name.to_string()))
            .collect()
    }

    #[test]
    fn test_nearest_marker() {
        let dir = TempDir::new("markers");
        for path in [
            "BUILD",
            "bazel/MODULE.bazel",
            "bazel/a/b/BUILD",
            "bazel/pants/pants.toml",
            "bazel/pants/a/BUILD",
            "please/.plzconfig",
            "please/BUILD",
            "blade/BLADE_ROOT",
            "blade/BUILD",
            "both/pants.toml",
            "both/WORKSPACE",
            "both/BUILD",
        ] {
            dir.write(path);
        }
        let expected = pairs(&[
            ("BUILD", "Bazel|Blade|Pants|please.build"),
            ("bazel/a/b/BUILD", "Bazel"),
            ("bazel/pants/a/BUILD", "Pants"),
            ("blade/BUILD", "Blade"),
            ("both/BUILD", "Bazel"),
            ("both/BUILD", "Pants"),
            ("please/BUILD", "please.build"),
        ]);
        let base = dir.0.clone();
        assert_eq!(expected, tools_of_build(&Meister::default(), base.clone()));
        // The hidden files are not reported, but are still used as markers.
        let meister = Meister::new(BuildToolDefs::default(), vec![IgnoreType::Hidden]).unwrap();
        assert_eq!(expected, tools_of_build(&meister, base));
    }

    #[test]
    fn test_marker_above_project() {
        let dir = TempDir::new("above");
        dir.write("pants.toml");
        dir.write("repo/a/b/BUILD");
        let base = dir.0.join("repo/a");
        let unknown = pairs(&[("b/BUILD", "Bazel|Blade|Pants|please.build")]);
        // not in a Git repository
        assert_eq!(unknown, tools_of_build(&Meister::default(), base.clone()));
        // The marker is outside the repository.
        dir.write("repo/.git/HEAD");
        assert_eq!(unknown, tools_of_build(&Meister::default(), base.clone()));
        dir.write("repo/WORKSPACE");
        assert_eq!(
            pairs(&[("b/BUILD", "Bazel")]),
            tools_of_build(&Meister::default(), base)
        );
    }

    #[test]
    fn test_markers_with_filters() {
        let dir = TempDir::new("filters");
        dir.write("BUILD");
        dir.write("bazel/WORKSPACE");
        dir.write("bazel/BUILD");
        let find = |filter| {
            let defs = BuildToolDefs::default().filter(filter);
            tools_of_build(&Meister::new(defs, vec![]).unwrap(), dir.0.clone())
        };
        assert_eq!(
            pairs(&[("BUILD", "Pants")]),
            find(Filter::includes(vec!["Pants"]))
        );
        assert_eq!(
            pairs(&[("BUILD", "Blade|Pants|please.build")]),
            find(Filter::excludes(vec!["Bazel"]))
        );
    }

    #[test]
    fn test_markers_in_archive() {
        let dir = TempDir::new("tar-markers");
        let archive = dir.0.join("test.tar");
        write_tar(
            &archive,
            &["p/a/BUILD", "p/b/BUILD", "p/b/BLADE_ROOT", "p/pants.toml"],
        );
        assert_eq!(
            pairs(&[("p/a/BUILD", "Pants"), ("p/b/BUILD", "Blade")]),
            tools_of_build(&Meister::default(), archive)
        );
    }

    /// Returns the names of the tools for `pyproject.toml` in the directory.
    fn python_tools(defs: BuildToolDefs, base: PathBuf) -> Vec<String> {
        let r = Meister::new(defs, vec![]).unwrap().find(base).unwrap();
        r.tools
            .iter()
            .filter(|t| t.path.ends_with("pyproject.toml"))
            .map(|t| t.def.name.clone())
            .collect()
    }

    #[test]
    fn test_contents() {
        let setuptools = "distutils/setuptools/distribution";
        for (index, (text, expected)) in [
            ("[tool.poetry]\nname = 'a'", vec!["Poetry"]),
            ("[tool.poetry.dependencies]", vec!["Poetry"]),
            (
                "build-backend = \"poetry.core.masonry.api\"",
                vec!["Poetry"],
            ),
            ("[[tool.uv.index]]", vec!["uv"]),
            ("build-backend='uv_build'", vec!["uv"]),
            ("[a]\r\n[tool.uv]\r\n", vec!["uv"]),
            ("build-backend = \"hatchling.build\"", vec!["Hatch"]),
            ("build-backend = \"pdm.backend\"", vec!["PDM"]),
            ("build-backend = \"flit_core.buildapi\"", vec!["Flit"]),
            ("requires = [\"setuptools>=61\"]", vec![setuptools]),
            (
                "build-backend = \"hatchling.build\"\n[tool.uv]",
                vec!["Hatch", "uv"],
            ),
            ("[tool.ruff]\n[tool.pytest.ini_options]", vec![]),
            ("# [tool.poetry]", vec![]),
            ("[tool.uvx]", vec![]),
        ]
        .into_iter()
        .enumerate()
        {
            let dir = TempDir::new(&format!("contents{index}"));
            std::fs::write(dir.0.join("pyproject.toml"), text).unwrap();
            let found = python_tools(BuildToolDefs::default(), dir.0.clone());
            assert_eq!(expected, found, "{text}");
        }
    }

    #[test]
    fn test_contents_and_markers() {
        let dir = TempDir::new("lock");
        let write = |path: &str, text: &str| {
            dir.write(path);
            std::fs::write(dir.0.join(path), text).unwrap();
        };
        write("pyproject.toml", "[project]");
        let find = |path: &str| python_tools(BuildToolDefs::default(), dir.0.join(path));
        assert!(find("").is_empty());
        write("uv.lock", "");
        assert_eq!(vec!["uv"], find(""));
        // The backend in the same directory is also reported.
        write("pyproject.toml", "build-backend = \"hatchling.build\"");
        assert_eq!(vec!["Hatch", "uv"], find(""));
        // The contents are stronger than the marker in the parent directory.
        write(".git/HEAD", "");
        write("a/pyproject.toml", "[tool.poetry]");
        write("b/pyproject.toml", "[project]");
        assert_eq!(vec!["Poetry"], find("a"));
        assert_eq!(vec!["uv"], find("b"));

        // The file belongs to uv, so it is not reported as another tool.
        let without_uv = BuildToolDefs::default().filter(Filter::excludes(vec!["uv"]));
        assert!(python_tools(without_uv, dir.0.join("b")).is_empty());
    }

    #[test]
    fn test_contents_in_archive() {
        let dir = TempDir::new("tar-contents");
        let archive = dir.0.join("test.tar");
        let mut builder = tar::Builder::new(std::fs::File::create(&archive).unwrap());
        for (path, text) in [
            ("p/a/pyproject.toml", "[tool.pdm]"),
            ("p/b/pyproject.toml", "[tool.ruff]"),
        ] {
            let mut header = tar::Header::new_gnu();
            header.set_size(text.len() as u64);
            builder
                .append_data(&mut header, path, text.as_bytes())
                .unwrap();
        }
        builder.into_inner().unwrap();
        assert_eq!(vec!["PDM"], python_tools(BuildToolDefs::default(), archive));

        let archive = PathBuf::from("../testdata/python.zip");
        assert_eq!(vec!["uv"], python_tools(BuildToolDefs::default(), archive));
    }

    #[test]
    fn test_invalid_contents() {
        let def = BuildToolDef::new("a".to_string(), vec!["b".to_string()], String::new());
        let contents = [("b".to_string(), vec!["(".to_string()])];
        let defs = BuildToolDefs::new(vec![def.with_contents(contents.into())]);
        assert!(Meister::new(defs, vec![]).is_err());
    }

    #[test]
    fn test_find_nested_path_patterns() {
        let dir = TempDir::new("nested");
        let nested = [
            ".devcontainer/devcontainer.json",
            ".vscode/tasks.json",
            "sub/.devcontainer/devcontainer.json",
            "sub/.vscode/tasks.json",
        ];
        nested.iter().for_each(|path| dir.write(path));
        dir.write("x.vscode/tasks.json");
        // GitHub reads only the workflows at the root of the repository.
        dir.write("sub/.github/workflows/a.yml");
        assert_eq!(nested[..], found_paths(dir.0.clone()));
    }

    #[test]
    fn test_matches1() {
        let def = BuildToolDef::new(
            "test".to_string(),
            vec!["*.rs".to_string()],
            "http://example.com".to_string(),
        );
        let matcher = build_matcher(&def, false);
        assert!(matcher.is_ok());
        if let Ok(d) = matcher {
            assert!(d.matches(&PathBuf::from("testdata/file1.rs")));
            assert!(d.matches(&PathBuf::from("file2.rs")));
        }
    }

    #[test]
    fn test_matches2() {
        let def = BuildToolDef::new(
            "test2".to_string(),
            vec!["some/dir/*.yaml".to_string()],
            "http://example.com".to_string(),
        );
        let matcher = build_matcher(&def, false);
        assert!(matcher.is_ok());
        if let Ok(d) = matcher {
            assert!(!d.matches(&PathBuf::from("hoge.yaml")));
            assert!(d.matches(&PathBuf::from("some/dir/file2.yaml")));
            assert!(!d.matches(&PathBuf::from("not/some/dir/file3.yaml")));
        }
    }

    #[test]
    fn test_matches3() {
        let def = BuildToolDef::new(
            "test2".to_string(),
            vec!["Somefile".to_string()],
            "http://example.com".to_string(),
        );
        let matcher = build_matcher(&def, false);
        assert!(matcher.is_ok());
        if let Ok(d) = matcher {
            assert!(d.matches(&PathBuf::from("Somefile")));
            assert!(d.matches(&PathBuf::from("some/dir/Somefile")));
        }
    }

    #[test]
    fn test_path_glob_matcher() {
        let matcher = PathGlobMatcher::new(".github/workflows/*.yml")
            .expect("failed to create PathGlobMatcher");
        assert!(matcher.matches(&PathBuf::from(".github/workflows/test.yml")));
        assert!(!matcher.matches(&PathBuf::from(
            "/home/tamada/btmeister/.github/workflows/test.yml"
        )));
    }

    #[test]
    fn test_path() {
        let path = PathBuf::from(".github/workflows/*.yml");
        let items = path.iter().collect::<Vec<_>>();
        assert_eq!(3, items.len());
        assert_eq!(".github", items[0]);
        assert_eq!("workflows", items[1]);
        assert_eq!("*.yml", items[2]);
    }

    #[test]
    fn test_lock_files() {
        let dir = TempDir::new("lock-files");
        let files = ["Cargo.toml", "Cargo.lock", "sub/yarn.lock", "uv.lock"];
        files.iter().for_each(|file| dir.write(file));
        let tar = dir.0.with_extension("tar");
        write_tar(
            &tar,
            &files
                .map(|file| format!("top/{file}"))
                .each_ref()
                .map(|s| s.as_str()),
        );

        for base in [dir.0.clone(), tar.clone()] {
            let find = |defs| {
                let found = Meister::new(defs, vec![]).unwrap().find(base.clone());
                let mut names = found
                    .unwrap()
                    .tools
                    .iter()
                    .map(|tool| {
                        let file = tool.path.file_name().unwrap().to_string_lossy();
                        format!("{file}: {}", tool.def.name)
                    })
                    .collect::<Vec<_>>();
                names.sort();
                names
            };
            let defs = BuildToolDefs::default();
            assert_eq!(vec!["Cargo.toml: Cargo"], find(defs));
            let expected = vec![
                "Cargo.lock: Cargo",
                "Cargo.toml: Cargo",
                "uv.lock: uv",
                "yarn.lock: Yarn",
            ];
            assert_eq!(
                expected,
                find(BuildToolDefs::default().include_lock_files())
            );
        }
        std::fs::remove_file(tar).unwrap();
    }

    #[test]
    fn test_skip_dirs() {
        let contains = |skip: &str, dir: &str| {
            SkipDirs::new(vec!["other".to_string(), skip.to_string()]).contains(Path::new(dir))
        };
        for skip in ["app", "./app", "app/", " app "] {
            assert!(contains(skip, "app"), "{skip}");
            assert!(contains(skip, "a/app/b"), "{skip}");
            assert!(!contains(skip, "myapp"), "{skip}");
            assert!(!contains(skip, "app2/b"), "{skip}");
            assert!(!contains(skip, ""), "{skip}");
        }
        assert!(contains("a/app", "a/app/b"));
        assert!(contains("a/app", "c/a/app"));
        assert!(!contains("a/app", "a/b/app"));
        assert!(!contains("a/app", "a"));
        for skip in ["", " ", ".", "./"] {
            assert!(!contains(skip, "app"), "{skip}");
        }
    }

    #[test]
    fn test_find_with_skips() {
        let dir = TempDir::new("vendor");
        let files = [
            "vendor/Makefile",
            "app/Cargo.toml",
            "app/vendor/x/Rakefile",
            "myvendor/pom.xml",
        ];
        let archive = dir.0.join("vendor.tar");
        let mut builder = tar::Builder::new(std::fs::File::create(&archive).unwrap());
        for file in files {
            dir.write(&format!("vendor/{file}"));
            let mut header = tar::Header::new_gnu();
            header.set_size(0);
            let path = format!("vendor/{file}");
            builder
                .append_data(&mut header, path, std::io::empty())
                .unwrap();
        }
        builder.into_inner().unwrap();

        let skips = vec!["vendor".to_string(), "Cargo.toml".to_string()];
        let meister = Meister::new_with_excludes(BuildToolDefs::default(), vec![], skips).unwrap();
        // The name of the project itself does not matter.
        for (project, root) in [(dir.0.join("vendor"), ""), (archive, "vendor/")] {
            let found = meister.find(project).unwrap();
            let mut paths = found
                .tools
                .iter()
                .map(|t| t.path.to_string_lossy().replace('\\', "/"))
                .collect::<Vec<_>>();
            paths.sort();
            let expected = ["app/Cargo.toml", "myvendor/pom.xml"];
            assert_eq!(expected.map(|p| format!("{root}{p}")).to_vec(), paths);
        }
    }

    #[test]
    fn test_loglevel_to_string() {
        assert_eq!(LogLevel::ERROR.to_string(), "error");
        assert_eq!(LogLevel::WARN.to_string(), "warn");
        assert_eq!(LogLevel::DEBUG.to_string(), "debug");
        assert_eq!(LogLevel::INFO.to_string(), "info");
        assert_eq!(LogLevel::TRACE.to_string(), "trace");
    }

    #[test]
    fn test_ignoretype_to_string() {
        assert_eq!(IgnoreType::Default.to_string(), "default");
        assert_eq!(IgnoreType::Hidden.to_string(), "hidden");
        assert_eq!(IgnoreType::Ignore.to_string(), "ignore");
        assert_eq!(IgnoreType::GitIgnore.to_string(), "gitignore");
        assert_eq!(IgnoreType::GitGlobal.to_string(), "gitglobal");
        assert_eq!(IgnoreType::GitExclude.to_string(), "gitexclude");
    }

    #[test]
    fn test_normalize_ignore_types() {
        let its = normalize_ignore_types(&[IgnoreType::Default]);
        assert_eq!(its.len(), 4);
        assert!(its.contains(&IgnoreType::Ignore));
        assert!(its.contains(&IgnoreType::GitGlobal));
        assert!(its.contains(&IgnoreType::GitIgnore));
        assert!(its.contains(&IgnoreType::GitExclude));

        let its = normalize_ignore_types(&[
            IgnoreType::Default,
            IgnoreType::Hidden,
            IgnoreType::GitIgnore,
        ]);
        assert_eq!(its.len(), 5);
        assert!(its.contains(&IgnoreType::Hidden));
        assert!(its.contains(&IgnoreType::Ignore));
        assert!(its.contains(&IgnoreType::GitGlobal));
        assert!(its.contains(&IgnoreType::GitIgnore));
        assert!(its.contains(&IgnoreType::GitExclude));
    }
}
