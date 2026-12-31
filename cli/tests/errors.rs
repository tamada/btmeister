use std::process::{Command, Output};

fn btmeister(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_btmeister-cli"))
        .arg("--no-user-defs")
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn test_broken_archive_keeps_other_results() {
    let dir = std::env::temp_dir().join(format!("btmeister-cli-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let broken = dir.join("broken.zip");
    std::fs::write(&broken, "This is not an archive.").unwrap();

    let output = btmeister(&[
        "--format",
        "csv",
        "../testdata/hello.tar",
        broken.to_str().unwrap(),
        "../testdata/hello.tar.gz",
    ]);
    std::fs::remove_dir_all(&dir).unwrap();

    assert_eq!(Some(1), output.status.code());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert_eq!(
        vec![
            "../testdata/hello.tar,hello/Cargo.toml,Cargo",
            "../testdata/hello.tar.gz,hello/Cargo.toml,Cargo",
        ],
        stdout.lines().collect::<Vec<_>>()
    );
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("broken.zip"), "{stderr}");
}

#[test]
fn test_errors_are_written_to_stderr() {
    let output = btmeister(&["not_exist_project"]);
    assert_eq!(Some(1), output.status.code());
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("not_exist_project"), "{stderr}");
}

#[cfg(unix)]
#[test]
fn test_unreadable_directory_keeps_other_results() {
    use std::fs::{create_dir_all, read_dir, set_permissions, write, Permissions};
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("btmeister-cli-dir-{}", std::process::id()));
    let secret = dir.join("secret");
    create_dir_all(&secret).unwrap();
    write(dir.join("Makefile"), "").unwrap();
    set_permissions(&secret, Permissions::from_mode(0o000)).unwrap();
    // The super user can read any directory.
    let readable = read_dir(&secret).is_ok();
    let output = btmeister(&["--format", "csv", dir.to_str().unwrap()]);
    set_permissions(&secret, Permissions::from_mode(0o755)).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    if readable {
        return;
    }

    assert_eq!(Some(1), output.status.code());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.ends_with(",Makefile,Make\n"), "{stdout}");
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("secret"), "{stderr}");
}

#[test]
fn test_version_has_definitions() {
    let stdout = |arg| String::from_utf8(btmeister(&[arg]).stdout).unwrap();
    let first = format!("btmeister-cli {}\n", env!("CARGO_PKG_VERSION"));
    let version = include_str!("../../assets/buildtools.version").trim();
    assert_eq!(first, stdout("-V"));
    assert_eq!(
        format!("{first}built-in definitions {version}\n"),
        stdout("--version")
    );
}
