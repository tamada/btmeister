mod csv;
mod default;
mod json;
mod markdown;
mod xml;
mod yaml;

use std::collections::BTreeMap;

use crate::cli::Format;
use crate::defs::BuildToolDef;
use crate::fmt::csv::Formatter as CsvFormatter;
use crate::fmt::default::Formatter as DefaultFormatter;
use crate::fmt::json::Formatter as JsonFormatter;
use crate::fmt::markdown::Formatter as MarkdownFormatter;
use crate::fmt::xml::Formatter as XmlFormatter;
use crate::fmt::yaml::Formatter as YamlFormatter;
use btmeister::{BuildTool, BuildTools, Result};

pub trait Formatter {
    #[cfg(test)]
    fn name(&self) -> &'static str;

    fn header_defs(&self) -> Option<String>;
    fn footer_defs(&self) -> Option<String>;

    fn format_def(&self, def: &BuildToolDef, first: bool) -> Result<String>;

    fn header_files(&self) -> Option<String>;
    fn footer_files(&self) -> Option<String>;
    fn format_files(&self, tools: &BuildTools, first: bool) -> Result<String>;
}

pub fn build_formatter(format: Format) -> Box<dyn Formatter> {
    match format {
        Format::Csv => Box::new(CsvFormatter {}),
        Format::Default => Box::new(DefaultFormatter {}),
        Format::Json => Box::new(JsonFormatter {}),
        Format::Markdown => Box::new(MarkdownFormatter {}),
        Format::Xml => Box::new(XmlFormatter {}),
        Format::Yaml => Box::new(YamlFormatter {}),
    }
}

/// Groups the detected build tools by name.
/// The result is ordered by name, so that the output is the same on every run.
pub(crate) fn convert_to_map(tools: &BuildTools) -> BTreeMap<String, Vec<&BuildTool>> {
    let mut map: BTreeMap<String, Vec<&BuildTool>> = BTreeMap::new();
    for bt in &tools.tools {
        map.entry(bt.def.name.clone()).or_default().push(bt);
    }
    map
}

#[cfg(test)]
pub fn fake_build_def() -> BuildToolDef {
    BuildToolDef::new(
        "Fake".to_string(),
        vec!["Fakefile".to_string()],
        "https://example.com".to_string(),
    )
}

#[cfg(test)]
pub fn fake_build_tools() -> btmeister::BuildTools {
    btmeister::BuildTools {
        base: std::path::PathBuf::from("fake/base/dir"),
        tools: vec![
            btmeister::BuildTool {
                path: "fake/base/dir/Fakefile".into(),
                def: fake_build_def(),
            },
            btmeister::BuildTool {
                path: "fake/base/dir/Makefile".into(),
                def: BuildToolDef::new(
                    "Make".to_string(),
                    vec!["Makefile".to_string()],
                    "https://example.com".to_string(),
                ),
            },
        ],
        warnings: vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_formatter() {
        assert_eq!("csv", build_formatter(Format::Csv).name());
        assert_eq!("default", build_formatter(Format::Default).name());
        assert_eq!("json", build_formatter(Format::Json).name());
        assert_eq!("markdown", build_formatter(Format::Markdown).name());
        assert_eq!("xml", build_formatter(Format::Xml).name());
        assert_eq!("yaml", build_formatter(Format::Yaml).name());
    }

    #[test]
    fn test_convert_to_map_is_sorted_and_grouped() {
        let tool = |name: &str, path: &str| BuildTool {
            path: path.into(),
            def: BuildToolDef::new(name.to_string(), vec![], "https://example.com".to_string()),
        };
        let tools = BuildTools {
            base: "base".into(),
            tools: vec![
                tool("Make", "base/b/Makefile"),
                tool("Cargo", "base/Cargo.toml"),
                tool("Make", "base/a/Makefile"),
                tool("Ant", "base/build.xml"),
            ],
            warnings: vec![],
        };
        let map = convert_to_map(&tools);
        assert_eq!(vec!["Ant", "Cargo", "Make"], map.keys().collect::<Vec<_>>());
        assert_eq!(2, map["Make"].len());
    }
}
