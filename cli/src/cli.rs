use clap::{Parser, ValueEnum};
use std::io::{self, BufRead};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use crate::downloaded;
use btmeister::defs;
use btmeister::{IgnoreType, LogLevel, MeisterError, Result};

/// The text for `--version`. `-V` prints only the first line.
static LONG_VERSION: LazyLock<String> = LazyLock::new(|| {
    let definitions = match downloaded::load() {
        Ok(Some(downloaded)) => format!("{} (downloaded)", downloaded.version),
        _ => format!("{} (built-in)", defs::embedded_version()),
    };
    format!("{}\ndefinitions {definitions}", env!("CARGO_PKG_VERSION"))
});

#[derive(Parser, Debug)]
#[clap(name = "btmeister", author, version, long_version = LONG_VERSION.as_str(), about, arg_required_else_help = true)]
pub(crate) struct Options {
    #[clap(flatten)]
    pub(crate) defopts: DefOpts,

    #[clap(flatten)]
    pub(crate) inputs: InputOpts,

    #[clap(flatten)]
    pub(crate) outputs: OutputOpts,

    #[arg(
        short,
        long,
        value_name = "LEVEL",
        default_value = "warn",
        help = "Specify the log level.",
        ignore_case = true
    )]
    pub(crate) level: LogLevel,

    #[cfg(debug_assertions)]
    #[clap(flatten)]
    pub(crate) compopts: CompletionOpts,
}

#[derive(Parser, Debug)]
pub(crate) struct FilterOpts {
    #[clap(short = 'I', long, value_name = "TOOL_NAME", help = "comma separated tool names to include. If start with '@', reads from file.", conflicts_with_all = [ "excludes", "include_files", "exclude_files" ])]
    pub(crate) includes: Option<String>,

    #[clap(short = 'E', long, value_name = "TOOL_NAME", help = "comma separated tool names to exclude. If start with '@', reads from file.", conflicts_with_all = [ "includes", "include_files", "exclude_files" ])]
    pub(crate) excludes: Option<String>,

    #[clap(long, value_name = "BUILD_FILE_NAME", help = "comma separated build file names to include. If start with '@', reads from file.", conflicts_with_all = [ "includes", "excludes", "exclude_files" ])]
    pub(crate) include_files: Option<String>,

    #[clap(long, value_name = "BUILD_FILE_NAME", help = "comma separated build file names to exclude. If start with '@', reads from file.", conflicts_with_all = [ "includes", "excludes", "include_files" ])]
    pub(crate) exclude_files: Option<String>,
}

#[cfg(debug_assertions)]
#[derive(Parser, Debug)]
pub(crate) struct CompletionOpts {
    #[arg(
        long = "generate-completion-files",
        help = "Generate completion files",
        hide = true
    )]
    pub(crate) completion: bool,

    #[arg(
        long = "completion-out-dir",
        value_name = "DIR",
        default_value = "assets/completions",
        help = "Output directory of completion files",
        hide = true
    )]
    pub(crate) dest: PathBuf,
}

#[derive(Parser, Debug, Clone)]
pub(crate) struct InputOpts {
    #[arg(
        short = 'i',
        long = "ignore-type",
        default_value = "default",
        ignore_case = true,
        value_enum,
        value_name = "IGNORE_TYPE",
        help = "Specify the ignore type."
    )]
    pub(crate) ignore_types: Vec<IgnoreType>,

    #[arg(
        short = 's',
        long = "skip-traverse",
        value_name = "SKIP_DIRs",
        value_delimiter = ',',
        help = "Specify the names or the relative paths of the directories to skip. Comma separated values are acceptable."
    )]
    pub(crate) skips: Vec<String>,

    #[arg(
        value_name = "PROJECTs",
        required = false,
        help = "The target project paths. If \"-\" was given, reads from stdin.
Also, the first character was \"@\", read from the file eliminating \"@\".
This parameters accept directories and archive files.
Supported archive files: tar, tar.bz2, tar.gz, tar.xz, tar.zstd, and zip."
    )]
    pub dirs: Vec<String>,
}

#[derive(Parser, Debug, Clone)]
pub(crate) struct OutputOpts {
    #[arg(
        short = 'L',
        long = "list-defs",
        help = "Print the build tools' definition list"
    )]
    pub(crate) list_defs: bool,

    #[arg(
        short,
        long,
        default_value_t = Format::Default,
        value_name = "FORMAT",
        value_enum,
        ignore_case = true,
        help = "Specify the output format"
    )]
    pub(crate) format: Format,
}

#[derive(Parser, Debug)]
pub(crate) struct DefOpts {
    #[arg(
        short = 'D',
        long,
        value_name = "DEFS_JSON",
        help = "Specify the definitions of the build tools, instead of all of the default ones."
    )]
    pub(crate) definition: Option<PathBuf>,

    #[arg(
        long,
        value_name = "DEFS_JSON",
        help = "Specify the additional definitions of the build tools. They override the definitions with the same names."
    )]
    pub(crate) append_defs: Option<PathBuf>,

    #[arg(
        long,
        help = "Use neither the user definition file nor the downloaded definitions."
    )]
    pub(crate) no_user_defs: bool,

    #[arg(
        long,
        conflicts_with = "dirs",
        help = "Download the latest definitions of the build tools, and use them from the next time. It needs curl."
    )]
    pub(crate) update_defs: bool,

    #[arg(
        long,
        help = "Detect the lock files, such as Cargo.lock, in addition to the build files."
    )]
    pub(crate) lock_files: bool,

    #[clap(flatten)]
    pub(crate) filter: FilterOpts,
}

#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, ValueEnum, Debug)]
pub enum Format {
    Csv,
    Default,
    Json,
    Markdown,
    Xml,
    Yaml,
}

/// Reads the items, one per line, ignoring blank lines and comments starting with "#".
/// `name` shows the source of the lines in the error message.
fn read_items(r: impl BufRead, name: &str) -> Result<Vec<String>> {
    let mut items = vec![];
    for (index, line) in r.lines().enumerate() {
        let line = line.map_err(|e| {
            let message = format!("{name}: line {}: {e}", index + 1);
            MeisterError::IO(io::Error::new(e.kind(), message))
        })?;
        let line = line.trim();
        if !line.is_empty() && !line.starts_with('#') {
            items.push(line.to_string());
        }
    }
    Ok(items)
}

/// Reads the items from the file. See [read_items] for the format.
pub(crate) fn read_items_from_file(filename: &str) -> Result<Vec<String>> {
    match std::fs::File::open(filename) {
        Ok(file) => read_items(io::BufReader::new(file), filename),
        Err(e) => {
            let message = format!("{filename}: {e}");
            Err(MeisterError::IO(io::Error::new(e.kind(), message)))
        }
    }
}

fn join_items(parent: &Path, items: Vec<String>) -> Vec<String> {
    items
        .iter()
        .map(|item| parent.join(item).to_string_lossy().to_string())
        .collect()
}

fn read_from_stdin() -> Result<Vec<String>> {
    read_items(io::stdin().lock(), "stdin").map(|items| join_items(Path::new("."), items))
}

fn read_from_file(filename: &str) -> Result<Vec<String>> {
    let parent = Path::new(filename).parent().unwrap_or(Path::new("."));
    read_items_from_file(filename).map(|items| join_items(parent, items))
}

fn convert_and_push_item(item: &str, result: &mut Vec<PathBuf>, errs: &mut Vec<MeisterError>) {
    let path = PathBuf::from(item);
    if !path.exists() {
        errs.push(MeisterError::ProjectNotFound(path));
    } else if path.is_file() {
        if btmeister::is_supported_archive_format(&path) {
            result.push(path);
        } else {
            errs.push(MeisterError::ProjectNotFound(path));
        }
    } else if path.is_dir() {
        result.push(path);
    } else {
        errs.push(MeisterError::ProjectNotFound(path));
    }
}

fn push_items_or_errs(
    r: Result<Vec<String>>,
    results: &mut Vec<PathBuf>,
    errs: &mut Vec<MeisterError>,
) {
    match r {
        Err(e) => errs.push(e),
        Ok(items) => {
            for item in items {
                convert_and_push_item(&item, results, errs)
            }
        }
    }
}

impl InputOpts {
    pub(crate) fn projects(&self) -> Result<Vec<PathBuf>> {
        let mut errs = vec![];
        let mut result = vec![];
        for item in self.dirs.iter() {
            if item == "-" {
                push_items_or_errs(read_from_stdin(), &mut result, &mut errs);
            } else if let Some(stripped) = item.strip_prefix('@') {
                push_items_or_errs(read_from_file(stripped), &mut result, &mut errs);
            } else {
                convert_and_push_item(item.as_str(), &mut result, &mut errs);
            }
        }
        if !errs.is_empty() {
            Err(MeisterError::Array(errs))
        } else if result.is_empty() {
            Err(MeisterError::NoProjectSpecified())
        } else {
            Ok(result)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_projects1() {
        let opts = Options::parse_from(["meister", "../testdata/fibonacci", "../testdata/hello"]);
        let projects = opts.inputs.projects();
        assert!(projects.is_ok());
        if let Ok(p) = projects {
            assert_eq!(2, p.len());
            assert_eq!(PathBuf::from("../testdata/fibonacci"), p[0]);
            assert_eq!(PathBuf::from("../testdata/hello"), p[1]);
        }
    }

    #[test]
    fn test_projects2() {
        let opts = Options::parse_from(["meister", "@../testdata/project_list.txt"]);
        let projects = opts.inputs.projects();
        if let Ok(p) = projects {
            assert_eq!(2, p.len());
            assert_eq!(PathBuf::from("../testdata/hello"), p[0]);
            assert_eq!(PathBuf::from("../testdata/fibonacci"), p[1]);
        } else {
            panic!("fatal: {projects:?}");
        }
    }

    #[test]
    fn test_not_exist_project() {
        let opts = Options::parse_from(["meister", "not_exist_project"]);
        let projects = opts.inputs.projects();
        assert!(projects.is_err());
        if let Err(MeisterError::Array(e)) = projects {
            assert_eq!(1, e.len());
            if let MeisterError::ProjectNotFound(p) = &e[0] {
                assert_eq!(&PathBuf::from("not_exist_project"), p);
            }
        }
    }

    #[test]
    fn test_invalid_project_list() {
        let opts = Options::parse_from(["meister", "@../testdata/invalid_project_list.txt"]);
        let projects = opts.inputs.projects();
        assert!(projects.is_err());
        if let Err(MeisterError::Array(e)) = projects {
            assert_eq!(2, e.len());
            if let MeisterError::ProjectNotFound(p) = &e[0] {
                assert_eq!(&PathBuf::from("../testdata/not_exist_project"), p);
            }
            if let MeisterError::ProjectNotFound(p) = &e[1] {
                assert_eq!(&PathBuf::from("../testdata/project_list.txt"), p);
            }
        }
    }

    #[test]
    fn test_unknownfile() {
        let opts = Options::parse_from(["meister", "@unknownfile"]);
        let projects = opts.inputs.projects();
        assert!(projects.is_err());
        if let Err(MeisterError::Array(e)) = projects {
            assert_eq!(1, e.len());
            if let MeisterError::IO(p) = &e[0] {
                assert_eq!(std::io::ErrorKind::NotFound, p.kind());
            }
        }
    }

    #[test]
    fn test_no_projects() {
        let opts = InputOpts {
            ignore_types: vec![],
            skips: vec![],
            dirs: vec![],
        };
        let projects = opts.projects();
        assert!(projects.is_err());
        match projects {
            Err(MeisterError::NoProjectSpecified()) => {}
            _ => panic!("fatal: {projects:?}"),
        }
    }
}
