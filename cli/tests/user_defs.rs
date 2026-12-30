use std::path::PathBuf;
use std::process::Command;

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str, files: &[&str]) -> Self {
        let name = format!("btmeister-cli-user-defs-{name}-{}", std::process::id());
        let dir = TempDir(std::env::temp_dir().join(name));
        let _ = std::fs::remove_dir_all(&dir.0);
        std::fs::create_dir_all(dir.0.join("p")).unwrap();
        std::fs::create_dir_all(dir.0.join("home")).unwrap();
        for file in files {
            std::fs::write(dir.0.join("p").join(file), "").unwrap();
        }
        dir
    }

    fn write_raw(&self, rel_path: &str, content: &str) -> PathBuf {
        let path = self.0.join(rel_path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, content).unwrap();
        path
    }

    fn write_defs(&self, rel_path: &str, defs: &[(&str, &str)]) -> PathBuf {
        let items = defs.iter().map(|(name, file)| {
            format!(r#"{{"name":"{name}","build-files":["{file}"],"url":"https://example.com"}}"#)
        });
        let json = format!("[{}]", items.collect::<Vec<_>>().join(","));
        self.write_raw(rel_path, &json)
    }

    fn default_user_defs_rel_path() -> &'static str {
        if cfg!(target_os = "macos") {
            "home/Library/Application Support/btmeister/buildtools.json"
        } else if cfg!(windows) {
            "appdata/btmeister/buildtools.json"
        } else {
            "home/.config/btmeister/buildtools.json"
        }
    }

    fn run_with_xdg(&self, use_xdg: bool, args: &[&str]) -> (Option<i32>, Vec<String>, String) {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_btmeister-cli"));
        cmd.current_dir(&self.0)
            .env_remove("RUST_LOG")
            .env_remove("XDG_CONFIG_HOME")
            .env_remove("APPDATA")
            .env_remove("USERPROFILE")
            .env("HOME", self.0.join("home"));
        if cfg!(windows) {
            cmd.env("APPDATA", self.0.join("appdata"));
        }
        if use_xdg {
            cmd.env("XDG_CONFIG_HOME", self.0.join("xdg"));
        }
        let output = cmd
            .args(["--format", "csv"])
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
fn test_user_defs_loaded_automatically_from_platform_dir() {
    let dir = TempDir::new("platform", &["Makefile", "my.mk", "mytool.conf"]);
    let user_path = dir.write_defs(
        TempDir::default_user_defs_rel_path(),
        &[("make", "my.mk"), ("MyTool", "mytool.conf")],
    );

    let (code, tools, stderr) = dir.run_with_xdg(false, &[]);
    assert_eq!(Some(0), code);
    assert_eq!(vec!["my.mk,make", "mytool.conf,MyTool"], tools);
    assert!(stderr.is_empty(), "{stderr}");

    let (code, _, stderr) = dir.run_with_xdg(false, &["--level", "info"]);
    assert_eq!(Some(0), code);
    assert!(
        stderr.contains(&format!(
            "load user definition from {:?}",
            user_path.to_string_lossy()
        )),
        "{stderr}"
    );
    assert!(
        stderr.contains("Make: the definition is overridden"),
        "{stderr}"
    );
}

#[cfg(not(windows))]
#[test]
fn test_user_defs_loaded_from_xdg_config_home() {
    let dir = TempDir::new("xdg", &["mytool.conf", "Cargo.toml"]);
    let xdg_path = dir.write_defs(
        "xdg/btmeister/buildtools.json",
        &[("XdgTool", "mytool.conf")],
    );
    // Platform default should be ignored when XDG_CONFIG_HOME is set.
    dir.write_defs(
        TempDir::default_user_defs_rel_path(),
        &[("DefaultTool", "mytool.conf")],
    );

    let (code, tools, stderr) = dir.run_with_xdg(true, &["--level", "info"]);
    assert_eq!(Some(0), code);
    assert_eq!(vec!["Cargo.toml,Cargo", "mytool.conf,XdgTool"], tools);
    assert!(
        stderr.contains(&format!(
            "load user definition from {:?}",
            xdg_path.to_string_lossy()
        )),
        "{stderr}"
    );
}

#[test]
fn test_append_defs_overrides_user_defs() {
    let dir = TempDir::new("priority", &["user.conf", "cli.conf", "BUILD"]);
    dir.write_defs(
        TempDir::default_user_defs_rel_path(),
        &[("MyTool", "user.conf"), ("UserBuild", "BUILD")],
    );
    dir.write_defs(
        "append.json",
        &[("mytool", "cli.conf"), ("CliBuild", "BUILD")],
    );

    let (code, tools, _) = dir.run_with_xdg(false, &["--append-defs", "append.json"]);
    assert_eq!(Some(0), code);
    assert_eq!(
        vec![
            "BUILD,CliBuild|UserBuild|Bazel|Blade|Pants|please.build",
            "cli.conf,mytool"
        ],
        tools
    );
}

#[test]
fn test_no_user_defs_disables_automatic_loading() {
    let dir = TempDir::new("disable", &["Makefile", "my.mk", "mytool.conf"]);
    dir.write_defs(
        TempDir::default_user_defs_rel_path(),
        &[("make", "my.mk"), ("MyTool", "mytool.conf")],
    );

    let (code, tools, stderr) = dir.run_with_xdg(false, &["--no-user-defs", "--level", "info"]);
    assert_eq!(Some(0), code);
    assert_eq!(vec!["Makefile,Make"], tools);
    assert!(!stderr.contains("load user definition"), "{stderr}");
}

#[test]
fn test_definition_ignores_user_defs() {
    let dir = TempDir::new("definition", &["custom.conf", "mytool.conf"]);
    dir.write_defs(
        TempDir::default_user_defs_rel_path(),
        &[("MyTool", "mytool.conf")],
    );
    dir.write_defs("custom.json", &[("CustomTool", "custom.conf")]);

    let (code, tools, stderr) =
        dir.run_with_xdg(false, &["--definition", "custom.json", "--level", "info"]);
    assert_eq!(Some(0), code);
    assert_eq!(vec!["custom.conf,CustomTool"], tools);
    assert!(!stderr.contains("load user definition"), "{stderr}");
}

#[test]
fn test_invalid_user_defs_is_error_unless_disabled() {
    let dir = TempDir::new("invalid", &["Cargo.toml"]);
    dir.write_raw(TempDir::default_user_defs_rel_path(), "{not valid json");

    let (code, tools, stderr) = dir.run_with_xdg(false, &[]);
    assert_eq!(Some(1), code);
    assert!(tools.is_empty());
    assert!(stderr.contains("parse error:"), "{stderr}");

    let (code, tools, stderr) = dir.run_with_xdg(false, &["--no-user-defs"]);
    assert_eq!(Some(0), code);
    assert_eq!(vec!["Cargo.toml,Cargo"], tools);
    assert!(stderr.is_empty(), "{stderr}");
}
