use std::path::{Path, PathBuf};
use std::process::Command;

struct TempDir(PathBuf);

impl TempDir {
    /// Makes a directory that has a project "p" with files of Cargo and Make.
    fn new(name: &str) -> Self {
        let name = format!("btmeister-cli-{name}-{}", std::process::id());
        let dir = TempDir(std::env::temp_dir().join(name));
        std::fs::create_dir_all(dir.0.join("p")).unwrap();
        dir.write("p/Cargo.toml", b"");
        dir.write("p/Makefile", b"");
        dir
    }

    fn write(&self, path: &str, data: &[u8]) {
        std::fs::write(self.0.join(path), data).unwrap();
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Runs the command, and returns the exit code, the names of the tools, and the messages.
fn run(dir: &Path, args: &[&str]) -> (Option<i32>, Vec<String>, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_btmeister-cli"))
        .current_dir(dir)
        .env_remove("RUST_LOG")
        .args(["--no-user-defs", "--format", "csv"])
        .args(args)
        .output()
        .unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();
    let mut tools = stdout
        .lines()
        .map(|line| line.rsplit(',').next().unwrap().to_string())
        .collect::<Vec<_>>();
    tools.sort();
    let stderr = String::from_utf8(output.stderr).unwrap();
    (output.status.code(), tools, stderr)
}

#[test]
fn test_unreadable_lists_are_errors() {
    let dir = TempDir::new("lists");
    dir.write("broken.txt", b"make\n\xff\xfe\ncargo\n");
    dir.write("projects.txt", b"p\n\xff\xfe\np\n");
    for option in ["-I", "-E", "--include-files", "--exclude-files"] {
        for (file, message) in [
            ("@missing.txt", "missing.txt: "),
            ("@broken.txt", "broken.txt: line 2: "),
        ] {
            let (code, tools, stderr) = run(&dir.0, &[option, file, "p"]);
            assert_eq!(Some(1), code, "{option} {file}");
            assert!(tools.is_empty(), "{option} {file}");
            assert!(stderr.contains(message), "{stderr}");
        }
    }
    let (code, tools, stderr) = run(&dir.0, &["@projects.txt"]);
    assert_eq!(Some(1), code);
    assert!(tools.is_empty());
    assert!(stderr.contains("projects.txt: line 2: "), "{stderr}");
}

#[test]
fn test_unknown_names_are_warned() {
    let dir = TempDir::new("names");
    for (args, expected, warned) in [
        (["-I", "make,Crago"], vec!["Make"], true),
        (["-E", "make,Crago"], vec!["Cargo"], true),
        (["--include-files", "makefile,Crago"], vec!["Make"], true),
        (["--exclude-files", "makefile,Crago"], vec!["Cargo"], true),
        (["-I", "make,,CARGO,"], vec!["Cargo", "Make"], false),
    ] {
        let (code, tools, stderr) = run(&dir.0, &[args[0], args[1], "p"]);
        assert_eq!(Some(0), code, "{args:?}");
        assert_eq!(expected, tools, "{args:?}");
        assert_eq!(warned, stderr.contains("Crago"), "{args:?}: {stderr}");
        assert_eq!(warned, !stderr.is_empty(), "{args:?}: {stderr}");
    }
    let (code, tools, stderr) = run(&dir.0, &["-I", ",", "p"]);
    assert_eq!(Some(0), code);
    assert!(tools.is_empty());
    assert!(stderr.contains("no names"), "{stderr}");
}

#[test]
fn test_names_from_file() {
    let dir = TempDir::new("comments");
    dir.write("names.txt", b"# comment\n\nmake\r\n  cargo \n");
    let (code, tools, stderr) = run(&dir.0, &["-I", "@names.txt", "p"]);
    assert_eq!(Some(0), code);
    assert_eq!(vec!["Cargo", "Make"], tools);
    assert!(stderr.is_empty(), "{stderr}");
}

#[test]
fn test_lock_files() {
    let dir = TempDir::new("locks");
    dir.write("p/Cargo.lock", b"");
    dir.write("p/yarn.lock", b"");
    let (code, tools, _) = run(&dir.0, &["p"]);
    assert_eq!(Some(0), code);
    assert_eq!(vec!["Cargo", "Make"], tools);
    let (code, tools, _) = run(&dir.0, &["--lock-files", "p"]);
    assert_eq!(Some(0), code);
    assert_eq!(vec!["Cargo", "Cargo", "Make", "Yarn"], tools);

    // The names of the lock files are unknown without the option.
    let filter = ["--include-files", "yarn.lock", "p"];
    let (_, tools, stderr) = run(&dir.0, &filter);
    assert!(tools.is_empty());
    assert!(stderr.contains("yarn.lock"), "{stderr}");
    let (_, tools, stderr) = run(&dir.0, &[&["--lock-files"], &filter[..]].concat());
    assert_eq!(vec!["Yarn"], tools);
    assert!(stderr.is_empty(), "{stderr}");
}
