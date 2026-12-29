use std::io::Write;

use crate::defs;
use crate::fmt::Formatter as FormatterTrait;
use btmeister::{BuildTools, MeisterError, Result};

pub(super) struct Formatter {}

/// Escapes the string for the contents of elements and the values of attributes.
fn escape(s: &str) -> String {
    let mut result = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => result.push_str("&amp;"),
            '<' => result.push_str("&lt;"),
            '>' => result.push_str("&gt;"),
            '"' => result.push_str("&quot;"),
            // Parsers normalize these characters, unless they are written as references.
            '\t' | '\n' | '\r' => result.push_str(&format!("&#{};", c as u32)),
            // XML 1.0 cannot have these characters, even as references.
            '\0'..='\x1f' | '\u{fffe}' | '\u{ffff}' => result.push('\u{fffd}'),
            _ => result.push(c),
        }
    }
    result
}

impl FormatterTrait for Formatter {
    #[cfg(test)]
    fn name(&self) -> &'static str {
        "xml"
    }

    fn header_defs(&self) -> Option<String> {
        Some("<?xml version=\"1.0\" ?>\n<build-tool-defs>\n".to_string())
    }

    fn footer_defs(&self) -> Option<String> {
        Some("</build-tool-defs>".to_string())
    }

    fn format_def(&self, def: &defs::BuildToolDef, _: bool) -> Result<String> {
        let list = |items: &[String], tag: &str, indent: &str| {
            items
                .iter()
                .map(|s| format!("{indent}<{tag}>{}</{tag}>\n", escape(s)))
                .collect::<String>()
        };
        let indent = " ".repeat(12);
        let mut result = format!(
            r#"    <build-tool-def>
        <name>{}</name>
        <build-files>
{}        </build-files>
        <url>{}</url>
"#,
            escape(&def.name),
            list(&def.build_files, "build-file", &indent),
            escape(&def.url)
        );
        if !def.lock_files.is_empty() {
            result += &format!(
                "        <lock-files>\n{}        </lock-files>\n",
                list(&def.lock_files, "lock-file", &indent)
            );
        }
        if !def.markers.is_empty() {
            result += &format!(
                "        <markers>\n{}        </markers>\n",
                list(&def.markers, "marker", &indent)
            );
        }
        if !def.contents.is_empty() {
            result += "        <contents>\n";
            for (file, patterns) in &def.contents {
                result += &format!(
                    "{indent}<content file-name=\"{}\">\n{}{indent}</content>\n",
                    escape(file),
                    list(patterns, "pattern", &" ".repeat(16))
                );
            }
            result += "        </contents>\n";
        }
        Ok(result + "    </build-tool-def>")
    }
    fn format_files(&self, tools: &BuildTools, _: bool) -> Result<String> {
        let mut result = Vec::<u8>::new();
        let _ = writeln!(
            result,
            r#"    <project>
        <base-path>{}</base-path>
        <build-files>"#,
            escape(&tools.base.display().to_string())
        );
        for bt in &tools.tools {
            let path_name = if let Ok(p) = bt.path.strip_prefix(tools.base.clone()) {
                p.display()
            } else {
                bt.path.display()
            };
            let _ = writeln!(
                result,
                r#"            <build-file tool-name="{}">{}</build-file>"#,
                escape(&bt.def.name),
                escape(&path_name.to_string())
            );
        }
        let _ = writeln!(result, "        </build-files>\n    </project>");
        String::from_utf8(result).map_err(|e| MeisterError::Fatal(format!("{e}")))
    }

    fn header_files(&self) -> Option<String> {
        Some("<?xml version=\"1.0\" ?>\n<build-tools>".to_string())
    }

    fn footer_files(&self) -> Option<String> {
        Some("</build-tools>".to_string())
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
        let result = formatter.format_def(&def, true);
        assert!(result.is_ok());
        if let Ok(r) = result {
            assert_eq!(
                r#"    <build-tool-def>
        <name>Fake</name>
        <build-files>
            <build-file>Fakefile</build-file>
        </build-files>
        <url>https://example.com</url>
    </build-tool-def>"#,
                r
            );
        }
    }

    #[test]
    fn test_header_and_footer() {
        let formatter = Formatter {};
        assert_eq!(
            Some("<?xml version=\"1.0\" ?>\n<build-tool-defs>\n".to_string()),
            formatter.header_defs()
        );
        assert_eq!(
            Some("</build-tool-defs>".to_string()),
            formatter.footer_defs()
        );
    }

    #[test]
    fn test_format_buildtools() {
        let formatter = Formatter {};
        let tools = crate::fmt::fake_build_tools();
        let result = formatter.format_files(&tools, false);
        assert!(result.is_ok());
        if let Ok(r) = result {
            assert_eq!(
                r#"    <project>
        <base-path>fake/base/dir</base-path>
        <build-files>
            <build-file tool-name="Fake">Fakefile</build-file>
            <build-file tool-name="Make">Makefile</build-file>
        </build-files>
    </project>
"#
                .to_string(),
                r
            );
        }
    }

    #[test]
    fn test_header_and_footer2() {
        let formatter = Formatter {};
        assert_eq!(
            Some("<?xml version=\"1.0\" ?>\n<build-tools>".to_string()),
            formatter.header_files()
        );
        assert_eq!(Some("</build-tools>".to_string()), formatter.footer_files());
    }
}
