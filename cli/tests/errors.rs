use std::process::{Command, Output};

fn btmeister(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_btmeister-cli"))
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
