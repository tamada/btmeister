use std::path::PathBuf;
use std::process::{Command, Output};

const VERSION: &str = include_str!("../../lib/assets/buildtools.version");

struct ConfigDir(PathBuf);

impl ConfigDir {
    fn new(name: &str) -> Self {
        let name = format!("btmeister-cli-downloaded-{name}-{}", std::process::id());
        let dir = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("btmeister")).unwrap();
        ConfigDir(dir)
    }

    fn write(&self, file: &str, content: &str) {
        std::fs::write(self.0.join("btmeister").join(file), content).unwrap();
    }

    fn write_downloaded(&self, version: &str) {
        let defs = def("Downloaded", "Cargo.toml");
        self.write(
            "downloaded.json",
            &format!(r#"{{"version":"{version}","definitions":[{defs}]}}"#),
        );
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_btmeister-cli"))
            .env_remove("RUST_LOG")
            .env("XDG_CONFIG_HOME", &self.0)
            .env("APPDATA", &self.0)
            .args(args)
            .output()
            .unwrap()
    }

    fn stdout(&self, args: &[&str]) -> String {
        let output = self.run(args);
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    }

    /// Returns the names of the tools found in the project of Cargo.
    fn find(&self, args: &[&str]) -> String {
        let stdout = self.stdout(&[args, &["--format", "csv", "../testdata/hello.tar"]].concat());
        let tools = stdout.lines().map(|line| line.rsplit(',').next().unwrap());
        tools.collect::<Vec<_>>().join(" ")
    }
}

impl Drop for ConfigDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn def(name: &str, file: &str) -> String {
    format!(r#"{{"name":"{name}","build-files":["{file}"],"url":"https://example.com"}}"#)
}

#[test]
fn test_version_shows_definitions_in_use() {
    let dir = ConfigDir::new("version");
    let first = format!("btmeister-cli {}\n", env!("CARGO_PKG_VERSION"));
    let built_in = format!("{first}definitions {} (built-in)\n", VERSION.trim());
    assert_eq!(first, dir.stdout(&["-V"]));
    assert_eq!(built_in, dir.stdout(&["--version"]));

    dir.write_downloaded("2000-01-01");
    assert_eq!(built_in, dir.stdout(&["--version"]));

    dir.write_downloaded("9999-01-01");
    assert_eq!(first, dir.stdout(&["-V"]));
    assert_eq!(
        format!("{first}definitions 9999-01-01 (downloaded)\n"),
        dir.stdout(&["--version"])
    );
}

#[test]
fn test_downloaded_definitions_are_used_if_newer() {
    let dir = ConfigDir::new("priority");
    dir.write_downloaded("2000-01-01");
    assert_eq!("Cargo", dir.find(&[]));

    dir.write_downloaded("9999-01-01");
    assert_eq!("Downloaded", dir.find(&[]));
    assert_eq!("Cargo", dir.find(&["--no-user-defs"]));
    let definition = ["--definition", "../lib/assets/buildtools.json"];
    assert_eq!("Cargo", dir.find(&definition));

    let user = format!("[{}]", def("downloaded", "main.rs"));
    dir.write("buildtools.json", &user);
    assert_eq!("downloaded", dir.find(&[]));
}

#[test]
fn test_broken_downloaded_definitions() {
    let dir = ConfigDir::new("broken");
    dir.write("downloaded.json", "{broken");
    let output = dir.run(&["../testdata/hello.tar"]);
    assert_eq!(Some(1), output.status.code());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("downloaded.json"), "{stderr}");
    assert_eq!("Cargo", dir.find(&["--no-user-defs"]));
}

#[test]
fn test_update_defs_does_not_accept_projects() {
    let dir = ConfigDir::new("conflict");
    let output = dir.run(&["--update-defs", "../testdata/hello.tar"]);
    assert_eq!(Some(2), output.status.code());
}
