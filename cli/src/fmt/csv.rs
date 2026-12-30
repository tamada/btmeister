use crate::defs;
use crate::fmt::Formatter as FormatterTrait;
use btmeister::{BuildTools, MeisterError, Result};
use std::io::Write;

pub(super) struct Formatter {
    /// Whether the lock files are listed in the definitions.
    pub(super) lock_files: bool,
}

/// Quotes the field if it has special characters (RFC 4180).
fn quote(field: &str) -> String {
    if field.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", field.replace('"', "\"\""))
    } else {
        field.to_string()
    }
}

impl FormatterTrait for Formatter {
    #[cfg(test)]
    fn name(&self) -> &'static str {
        "csv"
    }
    fn format_def(&self, def: &defs::BuildToolDef, _: bool) -> Result<String> {
        let name = quote(&def.name);
        let url = quote(&def.url);
        let result = def
            .files(self.lock_files)
            .map(|s| format!("{name},{},{url}", quote(s)))
            .collect::<Vec<String>>()
            .join("\n");
        Ok(result)
    }

    fn header_defs(&self) -> Option<String> {
        None
    }

    fn footer_defs(&self) -> Option<String> {
        None
    }

    fn format_files(&self, tools: &BuildTools, _: bool) -> Result<String> {
        let mut result = Vec::<u8>::new();
        let b = quote(&tools.base.display().to_string());
        for bt in &tools.tools {
            let path = bt.path.strip_prefix(&tools.base).unwrap_or(&bt.path);
            let path = quote(&path.display().to_string());
            let _ = writeln!(result, "{b},{path},{}", quote(&bt.def.name));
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

    #[test]
    fn test_format_csv() {
        let formatter = Formatter { lock_files: false };
        let def = crate::fmt::fake_build_def();
        let result = formatter.format_def(&def, false);
        assert!(result.is_ok());
        if let Ok(r) = result {
            assert_eq!("Fake,Fakefile,https://example.com".to_string(), r);
        }
        assert_eq!(None, formatter.header_defs());
        assert_eq!(None, formatter.footer_defs());
    }

    #[test]
    fn test_format_buildtools() {
        let formatter = Formatter { lock_files: false };
        let tools = crate::fmt::fake_build_tools();
        let result = formatter.format_files(&tools, false);
        assert!(result.is_ok());
        if let Ok(r) = result {
            assert_eq!(
                r#"fake/base/dir,Fakefile,Fake
fake/base/dir,Makefile,Make
"#
                .to_string(),
                r
            );
        }
        assert_eq!(None, formatter.header_files());
        assert_eq!(None, formatter.footer_files());
    }
}
