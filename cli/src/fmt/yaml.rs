use std::io::Write;

use crate::defs;
use crate::fmt::Formatter as FormatterTrait;
use btmeister::{BuildTools, MeisterError, Result};

pub(super) struct Formatter {}

/// Returns the double-quoted string of YAML.
/// All strings are quoted, since many plain strings have other meanings, such as `*.bzl` and `no`.
fn quote(s: &str) -> String {
    let mut result = String::with_capacity(s.len() + 2);
    // The string literals of JSON are also valid in YAML, except for a few characters.
    for c in serde_json::Value::from(s).to_string().chars() {
        match c {
            '\u{7f}'..='\u{9f}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{feff}'
            | '\u{fffe}'
            | '\u{ffff}' => result.push_str(&format!("\\u{:04x}", c as u32)),
            _ => result.push(c),
        }
    }
    result
}

impl FormatterTrait for Formatter {
    #[cfg(test)]
    fn name(&self) -> &'static str {
        "yaml"
    }

    fn header_defs(&self) -> Option<String> {
        None
    }

    fn footer_defs(&self) -> Option<String> {
        None
    }

    fn format_def(&self, def: &defs::BuildToolDef, _: bool) -> Result<String> {
        let list = |items: &[String], indent: &str| {
            items
                .iter()
                .map(|s| format!("\n{indent}- {}", quote(s)))
                .collect::<String>()
        };
        let mut result = format!(
            "- name: {}\n  build-files:{}\n  url: {}",
            quote(&def.name),
            list(&def.build_files, "  "),
            quote(&def.url)
        );
        if !def.lock_files.is_empty() {
            result += "\n  lock-files:";
            result += &list(&def.lock_files, "  ");
        }
        if !def.markers.is_empty() {
            result += "\n  markers:";
            result += &list(&def.markers, "  ");
        }
        if !def.contents.is_empty() {
            result += "\n  contents:";
            for (file, patterns) in &def.contents {
                result += &format!("\n    {}:{}", quote(file), list(patterns, "    "));
            }
        }
        Ok(result)
    }
    fn format_files(&self, tools: &BuildTools, _: bool) -> Result<String> {
        let mut result = Vec::<u8>::new();
        let _ = writeln!(
            result,
            r#"- project: {}
  build-files:"#,
            quote(&tools.base.display().to_string())
        );
        for bt in &tools.tools {
            let path_name = if let Ok(p) = bt.path.strip_prefix(tools.base.clone()) {
                p.display()
            } else {
                bt.path.display()
            };
            let _ = writeln!(
                result,
                r#"  - tool-name: {}
    file-path: {}"#,
                quote(&bt.def.name),
                quote(&path_name.to_string())
            );
        }
        String::from_utf8(result).map_err(|e| MeisterError::Fatal(format!("{e}")))
    }

    fn header_files(&self) -> Option<String> {
        None
    }

    fn footer_files(&self) -> Option<String> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fmt::fake_build_def;

    #[test]
    fn test_format_csv() {
        let formatter = Formatter {};
        let def = fake_build_def();
        let result = formatter.format_def(&def, false);
        assert!(result.is_ok());
        if let Ok(r) = result {
            assert_eq!(
                r#"- name: "Fake"
  build-files:
  - "Fakefile"
  url: "https://example.com""#
                    .to_string(),
                r
            );
        }
        assert_eq!(None, formatter.header_defs());
        assert_eq!(None, formatter.footer_defs());
    }

    #[test]
    fn test_format_buildtools() {
        let formatter = Formatter {};
        let tools = crate::fmt::fake_build_tools();
        let result = formatter.format_files(&tools, false);
        assert!(result.is_ok());
        if let Ok(r) = result {
            assert_eq!(
                r#"- project: "fake/base/dir"
  build-files:
  - tool-name: "Fake"
    file-path: "Fakefile"
  - tool-name: "Make"
    file-path: "Makefile"
"#
                .to_string(),
                r
            );
        }
        assert_eq!(None, formatter.header_files());
        assert_eq!(None, formatter.footer_files());
    }
}
