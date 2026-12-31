mod cli;
mod defs_builder;
mod downloaded;
mod fmt;

use crate::cli::InputOpts;
use crate::fmt::Formatter;
use btmeister::defs::{self, BuildToolDefs};
use btmeister::{BuildTools, Meister, MeisterError};
use btmeister::{LogLevel, Result};
use clap::Parser;

fn list_defs(defs: BuildToolDefs, f: Box<dyn Formatter>) -> Result<()> {
    if let Some(header) = f.header_defs() {
        println!("{header}");
    }
    let mut errs = vec![];
    for (index, def) in defs.iter().enumerate() {
        match f.format_def(def, index == 0) {
            Ok(s) => println!("{s}"),
            Err(e) => errs.push(e),
        }
    }
    if let Some(footer) = f.footer_defs() {
        println!("{footer}");
    }
    if errs.is_empty() {
        Ok(())
    } else {
        Err(MeisterError::Array(errs))
    }
}

fn print_results(r: Vec<BuildTools>, f: Box<dyn Formatter>) -> Result<()> {
    use std::io::Write;
    let mut errs = vec![];
    if let Some(header) = f.header_files() {
        println!("{header}");
    }
    for (i, bt) in r.iter().enumerate() {
        match f.format_files(bt, i == 0) {
            Ok(s) => print!("{s}"),
            Err(e) => errs.push(e),
        }
    }
    if let Some(footer) = f.footer_files() {
        println!("{footer}");
    }
    let _ = std::io::stdout().flush();
    if errs.is_empty() {
        Ok(())
    } else {
        Err(MeisterError::Array(errs))
    }
}

/// Finds the build tools of each project.
/// The errors of some projects do not affect the results of the others.
fn find_bt(defs: BuildToolDefs, opts: InputOpts) -> Result<(Vec<BuildTools>, Vec<MeisterError>)> {
    let meister = Meister::new_with_excludes(defs, opts.ignore_types.clone(), opts.skips.clone())?;
    let mut errs = vec![];
    let mut result = vec![];
    for project in opts.projects()? {
        match meister.find(project) {
            Ok(r) => {
                errs.extend(r.warnings.iter().cloned().map(MeisterError::Warning));
                result.push(r);
            }
            Err(e) => errs.push(e),
        }
    }
    Ok((result, errs))
}

#[cfg(debug_assertions)]
mod gencomp {
    use crate::cli::Options;
    use btmeister::Result;
    use clap::{Command, CommandFactory};
    use clap_complete::Shell;
    use std::fs::File;
    use std::path::{Path, PathBuf};

    fn generate(s: Shell, app: &mut Command, outdir: &Path, file: &str) -> Result<()> {
        let destfile = outdir.join(file);
        log::info!("generate completions for {}: {}", s, destfile.display());
        if let Err(e) = std::fs::create_dir_all(destfile.parent().unwrap()) {
            return Err(btmeister::MeisterError::IO(e));
        }
        match File::create(destfile) {
            Ok(mut dest) => {
                clap_complete::generate(s, app, "btmeister", &mut dest);
                Ok(())
            }
            Err(e) => Err(btmeister::MeisterError::IO(e)),
        }
    }

    /// Build the command without the hidden options.
    /// They exist only in debug builds, so the completions must not suggest them.
    fn command_for_completions() -> Command {
        let app = Options::command();
        let args = app.get_arguments().filter(|a| !a.is_hide_set()).cloned();
        Command::new("btmeister")
            .version(env!("CARGO_PKG_VERSION"))
            .args(args)
    }

    pub(crate) fn generate_completions(outdir: PathBuf) -> Result<()> {
        let mut app = command_for_completions();
        app.set_bin_name("btmeister");
        let mut errs = vec![];
        let shells = vec![
            (Shell::Bash, "bash/btmeister"),
            (Shell::Elvish, "elvish/btmeister"),
            (Shell::Fish, "fish/btmeister"),
            (Shell::PowerShell, "powershell/btmeister"),
            (Shell::Zsh, "zsh/_btmeister"),
        ];
        for (shell, file) in shells {
            if let Err(e) = generate(shell, &mut app, &outdir, file) {
                errs.push(e);
            }
        }
        if errs.is_empty() {
            Ok(())
        } else {
            Err(btmeister::MeisterError::Array(errs))
        }
    }
}

fn perform(opts: cli::Options) -> Result<()> {
    if opts.defopts.update_defs {
        println!("{}", downloaded::update()?);
        return Ok(());
    }
    let (input_opts, output_opts, defopts) = (opts.inputs, opts.outputs, opts.defopts);
    #[cfg(debug_assertions)]
    let compopts = opts.compopts;
    let lock_files = defopts.lock_files;
    let defs = defs_builder::construct(defopts)?;
    if cfg!(debug_assertions) {
        #[cfg(debug_assertions)]
        if compopts.completion {
            return gencomp::generate_completions(compopts.dest);
        }
    }
    let formatter = fmt::build_formatter(output_opts.format, lock_files);
    if output_opts.list_defs {
        list_defs(defs, formatter)
    } else {
        let (results, mut errs) = find_bt(defs, input_opts)?;
        if !results.is_empty() {
            if let Err(e) = print_results(results, formatter) {
                errs.push(e);
            }
        }
        if errs.is_empty() {
            Ok(())
        } else {
            Err(MeisterError::Array(errs))
        }
    }
}

fn errors_to_string(e: MeisterError) -> String {
    use MeisterError::*;
    match e {
        Array(errs) => errs
            .into_iter()
            .map(errors_to_string)
            .collect::<Vec<String>>()
            .join("\n"),
        Fatal(m) => format!("fatal: {m}"),
        IO(e) => format!("io error: {e}"),
        Json(e) => format!("parse error: {e}"),
        NotImplemented => "not implemented yet.".to_string(),
        NotProject(file) => format!("{file}: not project"),
        NoProjectSpecified() => "no project specified.".to_string(),
        ProjectNotFound(p) => format!("{}: project not found", p.display()),
        UnsupportedArchiveFormat(f) => format!("{f}: unsupported archive format"),
        Warning(m) => format!("warning: {m}"),
    }
}

fn print_error(e: MeisterError) {
    eprintln!("{}", errors_to_string(e));
}

fn init_logs(level: &LogLevel) {
    match level {
        btmeister::LogLevel::ERROR => std::env::set_var("RUST_LOG", "error"),
        btmeister::LogLevel::WARN => std::env::set_var("RUST_LOG", "warn"),
        btmeister::LogLevel::INFO => std::env::set_var("RUST_LOG", "info"),
        btmeister::LogLevel::DEBUG => std::env::set_var("RUST_LOG", "debug"),
        btmeister::LogLevel::TRACE => std::env::set_var("RUST_LOG", "trace"),
    };
    match env_logger::try_init() {
        Ok(_) => log::info!("set log level to {level}"),
        Err(_) => log::info!("set log level to {level} (no tty)"),
    }
}

fn rust_main(args: Vec<String>) -> Result<()> {
    let opts = cli::Options::parse_from(args);
    init_logs(&opts.level);
    perform(opts)
}

fn main() {
    match rust_main(std::env::args().collect()) {
        Ok(_) => {}
        Err(e) => {
            print_error(e);
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    #[test]
    fn test_error_message() {
        use MeisterError::*;
        assert_eq!("fatal: test", errors_to_string(Fatal("test".to_string())));
        assert_eq!(
            "io error: test",
            errors_to_string(IO(std::io::Error::other("test",)))
        );
        assert_eq!(
            "parse error: missing field `test`",
            errors_to_string(Json(serde::de::Error::missing_field("test")))
        );
        assert_eq!("not implemented yet.", errors_to_string(NotImplemented));
        assert_eq!(
            "no project specified.",
            errors_to_string(NoProjectSpecified())
        );
        assert_eq!(
            "test: project not found",
            errors_to_string(ProjectNotFound(PathBuf::from("test")))
        );
        assert_eq!(
            "test: unsupported archive format",
            errors_to_string(UnsupportedArchiveFormat("test".to_string())),
        );
        assert_eq!(
            "warning: test",
            errors_to_string(Warning("test".to_string()))
        );
        assert_eq!(
            "fatal: test\nfatal: test2",
            errors_to_string(Array(vec![
                Fatal("test".to_string()),
                Fatal("test2".to_string())
            ]))
        );
    }

    #[test]
    fn test_success() {
        let r = rust_main(
            [
                "btmeister",
                "--no-user-defs",
                "../testdata/fibonacci",
                "--format",
                "json",
            ]
            .iter()
            .map(|s| s.to_string())
            .collect(),
        );
        assert!(r.is_ok());
    }

    #[test]
    fn test_success_list_defs() {
        let r = rust_main(
            [
                "btmeister",
                "--no-user-defs",
                "../testdata/fibonacci",
                "--list-defs",
                "--format",
                "json",
            ]
            .iter()
            .map(|s| s.to_string())
            .collect(),
        );
        assert!(r.is_ok());
    }

    #[test]
    fn test_project_not_found() {
        let r = rust_main(
            ["btmeister", "--no-user-defs", "unknown/project"]
                .iter()
                .map(|s| s.to_string())
                .collect(),
        );
        assert!(r.is_err());
    }

    #[test]
    fn test_gencomp() {
        use std::path::PathBuf;
        let r = rust_main(
            [
                "btmeister",
                "--no-user-defs",
                "--generate-completion-files",
                "--completion-out-dir",
                "testgencomp",
            ]
            .iter()
            .map(|s| s.to_string())
            .collect(),
        );
        assert!(r.is_ok());
        assert!(PathBuf::from("testgencomp/bash/btmeister").exists());
        assert!(PathBuf::from("testgencomp/elvish/btmeister").exists());
        assert!(PathBuf::from("testgencomp/fish/btmeister").exists());
        assert!(PathBuf::from("testgencomp/powershell/btmeister").exists());
        assert!(PathBuf::from("testgencomp/zsh/_btmeister").exists());

        let zsh = std::fs::read_to_string("testgencomp/zsh/_btmeister").unwrap();
        assert!(zsh.contains("--include-files"));
        assert!(!zsh.contains("completion-out-dir"));
        assert!(!zsh.contains("generate-completion-files"));

        std::fs::remove_dir_all("testgencomp").unwrap();
    }
}
