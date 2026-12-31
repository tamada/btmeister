use std::fs::{create_dir_all, remove_dir_all, write};
use std::process::Command;

#[test]
fn test_skip_traverse() {
    let dir = std::env::temp_dir().join(format!("btmeister-cli-skip-{}", std::process::id()));
    for file in ["vendor/Makefile", "lib/x/Rakefile", "app/Cargo.toml"] {
        let file = dir.join(file);
        create_dir_all(file.parent().unwrap()).unwrap();
        write(file, "").unwrap();
    }
    let find = |args: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_btmeister-cli"))
            .args(args)
            .args(["--no-user-defs", "--format", "csv"])
            .arg(&dir)
            .output()
            .unwrap();
        assert!(output.status.success());
        let stdout = String::from_utf8(output.stdout).unwrap();
        let mut tools = stdout
            .lines()
            .map(|line| line.rsplit(',').next().unwrap().to_string())
            .collect::<Vec<_>>();
        tools.sort();
        tools
    };
    let all = find(&[]);
    let one = find(&["-s", "vendor"]);
    let comma = find(&["--skip-traverse", "vendor,lib/x"]);
    let repeated = find(&["-s", "vendor", "-s", "lib"]);
    remove_dir_all(&dir).unwrap();

    assert_eq!(vec!["Cargo", "Make", "Rake"], all);
    assert_eq!(vec!["Cargo", "Rake"], one);
    assert_eq!(vec!["Cargo"], comma);
    assert_eq!(vec!["Cargo"], repeated);
}
