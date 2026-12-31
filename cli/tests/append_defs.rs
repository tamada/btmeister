use std::path::PathBuf;
use std::process::Command;

struct TempDir(PathBuf);

impl TempDir {
    /// Makes a directory that has a project "p" with the given files.
    fn new(name: &str, files: &[&str]) -> Self {
        let name = format!("btmeister-cli-{name}-{}", std::process::id());
        let dir = TempDir(std::env::temp_dir().join(name));
        std::fs::create_dir_all(dir.0.join("p")).unwrap();
        for file in files {
            std::fs::write(dir.0.join("p").join(file), "").unwrap();
        }
        dir
    }

    /// Runs the command with the additional definitions of the names and the build files.
    /// Returns the exit code, the pairs of the files and the tools, and the messages.
    fn run(&self, defs: &[(&str, &str)], args: &[&str]) -> (Option<i32>, Vec<String>, String) {
        let items = defs.iter().map(|(name, file)| {
            format!(r#"{{"name":"{name}","build-files":["{file}"],"url":"https://example.com"}}"#)
        });
        let json = format!("[{}]", items.collect::<Vec<_>>().join(","));
        std::fs::write(self.0.join("defs.json"), json).unwrap();

        let output = Command::new(env!("CARGO_BIN_EXE_btmeister-cli"))
            .current_dir(&self.0)
            .env_remove("RUST_LOG")
            .args([
                "--no-user-defs",
                "--format",
                "csv",
                "--append-defs",
                "defs.json",
            ])
            .args(args)
            .arg("p")
            .output()
            .unwrap();
        let stdout = String::from_utf8(output.stdout).unwrap();
        let mut tools = stdout
            .lines()
            .map(|line| line.split_once(',').unwrap().1.to_string())
            .collect::<Vec<_>>();
        tools.sort();
        let stderr = String::from_utf8(output.stderr).unwrap();
        (output.status.code(), tools, stderr)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn test_same_name_overrides() {
    let dir = TempDir::new("override", &["Makefile", "my.mk", "Cargo.toml"]);
    let defs = [("make", "my.mk")];
    let (code, tools, stderr) = dir.run(&defs, &[]);
    assert_eq!(Some(0), code);
    assert_eq!(vec!["Cargo.toml,Cargo", "my.mk,make"], tools);
    assert!(stderr.is_empty(), "{stderr}");

    let (_, _, stderr) = dir.run(&defs, &["--level", "info"]);
    assert!(
        stderr.contains("Make: the definition is overridden"),
        "{stderr}"
    );
}

#[test]
fn test_appended_definitions_come_first() {
    let dir = TempDir::new("first", &["BUILD"]);
    let defs = [("MyTool", "BUILD")];
    let (_, tools, _) = dir.run(&defs, &[]);
    assert_eq!(vec!["BUILD,MyTool|Bazel|Blade|Pants|please.build"], tools);
    let (_, tools, _) = dir.run(&defs, &["-E", "Bazel,Blade,Pants,please.build"]);
    assert_eq!(vec!["BUILD,MyTool"], tools);
}

#[test]
fn test_same_name_twice_is_error() {
    let dir = TempDir::new("twice", &["Makefile"]);
    let (code, tools, stderr) = dir.run(&[("Make", "a"), ("make", "b")], &[]);
    assert_eq!(Some(1), code);
    assert!(tools.is_empty());
    assert!(stderr.contains("defs.json"), "{stderr}");
    assert!(stderr.contains("make: defined more than once"), "{stderr}");
}

#[test]
fn test_broken_append_defs_shows_path() {
    let dir = TempDir::new("broken-append", &["Makefile"]);
    std::fs::write(dir.0.join("broken.json"), "{not valid json").unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_btmeister-cli"))
        .current_dir(&dir.0)
        .env_remove("RUST_LOG")
        .args([
            "--no-user-defs",
            "--format",
            "csv",
            "--append-defs",
            "broken.json",
            "p",
        ])
        .output()
        .unwrap();
    assert_eq!(Some(1), output.status.code());
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("parse error:"), "{stderr}");
    assert!(stderr.contains("broken.json"), "{stderr}");

    let output = Command::new(env!("CARGO_BIN_EXE_btmeister-cli"))
        .current_dir(&dir.0)
        .env_remove("RUST_LOG")
        .args([
            "--no-user-defs",
            "--format",
            "csv",
            "--append-defs",
            "missing.json",
            "p",
        ])
        .output()
        .unwrap();
    assert_eq!(Some(1), output.status.code());
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("io error:"), "{stderr}");
    assert!(stderr.contains("missing.json"), "{stderr}");
}
