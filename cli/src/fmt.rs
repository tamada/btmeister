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

/// If `lock_files` is true, the lists of the definitions have the lock files in all formats.
/// Otherwise, only the formats that can tell them from the build files have them.
pub fn build_formatter(format: Format, lock_files: bool) -> Box<dyn Formatter> {
    match format {
        Format::Csv => Box::new(CsvFormatter { lock_files }),
        Format::Default => Box::new(DefaultFormatter { lock_files }),
        Format::Json => Box::new(JsonFormatter {}),
        Format::Markdown => Box::new(MarkdownFormatter { lock_files }),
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
        assert_eq!("csv", build_formatter(Format::Csv, false).name());
        assert_eq!("default", build_formatter(Format::Default, false).name());
        assert_eq!("json", build_formatter(Format::Json, false).name());
        assert_eq!("markdown", build_formatter(Format::Markdown, false).name());
        assert_eq!("xml", build_formatter(Format::Xml, false).name());
        assert_eq!("yaml", build_formatter(Format::Yaml, false).name());
    }

    #[test]
    fn test_list_lock_files() {
        let def = fake_build_def().with_lock_files(vec!["Fake.lock".to_string()]);
        for format in [Format::Csv, Format::Default, Format::Markdown] {
            for lock_files in [false, true] {
                let f = build_formatter(format, lock_files);
                let text = f.format_def(&def, true).unwrap();
                assert!(text.contains("Fakefile"));
                assert_eq!(lock_files, text.contains("Fake.lock"), "{text}");
            }
        }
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

    /// The strings that have special meanings in some formats.
    const SPECIALS: [&str; 16] = [
        "a,b",
        "q\"uote",
        "it's",
        "back\\slash",
        "amp&<lt>]]>",
        "*.bzl",
        "- star: #x",
        "no",
        "1.0",
        " spaces ",
        "new\nline",
        "cr\r\nlf",
        "tab\tx",
        "\u{7f}\u{85}\u{2028}\u{feff}",
        "日本語 😀",
        "",
    ];

    const SPECIAL_BASE: &str = "base, \"&<*\\";

    /// Formats two projects whose base, paths, and tool names are the special strings.
    fn format_specials(format: Format) -> String {
        let project = || BuildTools {
            base: SPECIAL_BASE.into(),
            tools: SPECIALS
                .iter()
                .map(|s| BuildTool {
                    path: s.into(),
                    def: BuildToolDef::new(s.to_string(), vec![], String::new()),
                })
                .collect(),
            warnings: vec![],
        };
        let f = build_formatter(format, false);
        let mut result = f.header_files().map(|h| h + "\n").unwrap_or_default();
        result += &f.format_files(&project(), true).unwrap();
        result += &f.format_files(&project(), false).unwrap();
        result + &f.footer_files().unwrap_or_default()
    }

    /// Formats the definitions whose names, build files, and URLs are the special strings.
    fn format_special_defs(format: Format) -> String {
        let f = build_formatter(format, false);
        let mut lines = f.header_defs().into_iter().collect::<Vec<_>>();
        for (i, s) in SPECIALS.iter().enumerate() {
            let files = vec![s.to_string(), "b".to_string()];
            let contents = [(s.to_string(), vec![s.to_string()])];
            let def = BuildToolDef::new(s.to_string(), files, s.to_string())
                .with_lock_files(vec![s.to_string()])
                .with_markers(vec![s.to_string()])
                .with_contents(contents.into());
            lines.push(f.format_def(&def, i == 0).unwrap());
        }
        lines.extend(f.footer_defs());
        lines.join("\n")
    }

    #[test]
    fn test_parse_json() {
        let projects: serde_json::Value =
            serde_json::from_str(&format_specials(Format::Json)).unwrap();
        assert_eq!(2, projects.as_array().unwrap().len());
        assert_eq!(SPECIAL_BASE, projects[1]["base"]);
        let defs: serde_json::Value =
            serde_json::from_str(&format_special_defs(Format::Json)).unwrap();
        for (i, s) in SPECIALS.iter().enumerate() {
            assert_eq!(*s, projects[1]["build-tools"][i]["path"]);
            assert_eq!(*s, projects[1]["build-tools"][i]["tool-name"]);
            assert_eq!(*s, defs[i]["name"]);
            assert_eq!(*s, defs[i]["build-files"][0]);
            assert_eq!(*s, defs[i]["url"]);
            assert_eq!(*s, defs[i]["lock-files"][0]);
            assert_eq!(*s, defs[i]["markers"][0]);
            assert_eq!(*s, defs[i]["contents"][s][0]);
        }
    }

    #[test]
    fn test_json_is_available_as_definitions() {
        let f = build_formatter(Format::Json, false);
        let defs = btmeister::defs::BuildToolDefs::default();
        let mut json = f.header_defs().unwrap();
        for (i, def) in defs.iter().enumerate() {
            json += &f.format_def(def, i == 0).unwrap();
        }
        json += &f.footer_defs().unwrap();
        let original: serde_json::Value =
            serde_json::from_str(include_str!("../../lib/assets/buildtools.json")).unwrap();
        assert_eq!(
            original,
            serde_json::from_str::<serde_json::Value>(&json).unwrap()
        );
    }

    #[test]
    fn test_parse_yaml() {
        use yaml_rust2::YamlLoader;
        let projects = &YamlLoader::load_from_str(&format_specials(Format::Yaml)).unwrap()[0];
        assert_eq!(2, projects.as_vec().unwrap().len());
        assert_eq!(Some(SPECIAL_BASE), projects[1]["project"].as_str());
        let defs = &YamlLoader::load_from_str(&format_special_defs(Format::Yaml)).unwrap()[0];
        for (i, s) in SPECIALS.iter().enumerate() {
            let tool = &projects[1]["build-files"][i];
            assert_eq!(Some(*s), tool["file-path"].as_str());
            assert_eq!(Some(*s), tool["tool-name"].as_str());
            assert_eq!(Some(*s), defs[i]["name"].as_str());
            assert_eq!(Some(*s), defs[i]["build-files"][0].as_str());
            assert_eq!(Some(*s), defs[i]["url"].as_str());
            assert_eq!(Some(*s), defs[i]["lock-files"][0].as_str());
            assert_eq!(Some(*s), defs[i]["markers"][0].as_str());
            assert_eq!(Some(*s), defs[i]["contents"][*s][0].as_str());
        }
    }

    #[test]
    fn test_parse_xml() {
        let texts = |xml: &str, name: &str| {
            let doc = roxmltree::Document::parse(xml).unwrap();
            doc.descendants()
                .filter(|n| n.has_tag_name(name))
                .map(|n| n.text().unwrap_or_default().to_string())
                .collect::<Vec<_>>()
        };
        let projects = format_specials(Format::Xml);
        assert_eq!(vec![SPECIAL_BASE; 2], texts(&projects, "base-path"));
        assert_eq!(SPECIALS.repeat(2), texts(&projects, "build-file"));
        let doc = roxmltree::Document::parse(&projects).unwrap();
        let names = doc.descendants().filter_map(|n| n.attribute("tool-name"));
        assert_eq!(SPECIALS.repeat(2), names.collect::<Vec<_>>());

        let defs = format_special_defs(Format::Xml);
        assert_eq!(SPECIALS.to_vec(), texts(&defs, "name"));
        assert_eq!(SPECIALS.to_vec(), texts(&defs, "url"));
        assert_eq!(2 * SPECIALS.len(), texts(&defs, "build-file").len());
        assert_eq!(SPECIALS.to_vec(), texts(&defs, "lock-file"));
        assert_eq!(SPECIALS.to_vec(), texts(&defs, "marker"));
        assert_eq!(SPECIALS.to_vec(), texts(&defs, "pattern"));
        let doc = roxmltree::Document::parse(&defs).unwrap();
        let files = doc.descendants().filter_map(|n| n.attribute("file-name"));
        assert_eq!(SPECIALS.to_vec(), files.collect::<Vec<_>>());
    }

    #[test]
    fn test_xml_without_control_characters() {
        let def = BuildToolDef::new("a\u{7}b".to_string(), vec![], String::new());
        let xml = build_formatter(Format::Xml, false)
            .format_def(&def, true)
            .unwrap();
        assert!(xml.contains("<name>a\u{fffd}b</name>"));
    }

    #[test]
    fn test_parse_csv() {
        let parse = |text: String| {
            ::csv::ReaderBuilder::new()
                .has_headers(false)
                .from_reader(text.as_bytes())
                .into_records()
                .map(|r| r.unwrap().iter().map(str::to_string).collect())
                .collect::<Vec<Vec<String>>>()
        };
        let projects = parse(format_specials(Format::Csv));
        let defs = parse(format_special_defs(Format::Csv));
        assert_eq!(2 * SPECIALS.len(), projects.len());
        assert_eq!(2 * SPECIALS.len(), defs.len());
        for (i, s) in SPECIALS.iter().enumerate() {
            assert_eq!(vec![SPECIAL_BASE, s, s], projects[i]);
            assert_eq!(vec![*s, s, s], defs[2 * i]);
        }
    }
}
