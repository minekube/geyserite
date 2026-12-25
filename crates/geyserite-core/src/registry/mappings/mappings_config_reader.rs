//! Custom mappings configuration loader.
//!
//! Ported from: org/geysermc/geyser/registry/mappings/MappingsConfigReader.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/mappings/MappingsConfigReader.java

use crate::registry::mappings::MappingsType;
use crate::GeyserImpl;
use serde_json::{Map as JsonMap, Value as JsonValue};
use std::fs;
use std::path::{Path, PathBuf};

/// Loads typed custom mappings from the standalone configuration directory.
pub struct MappingsConfigReader;

impl MappingsConfigReader {
    /// Loads mappings for one mapping type from every JSON file below `custom_mappings`.
    pub fn load_custom_mappings_from_json<K, V>(
        mapping_type: &MappingsType<K, V>,
        consumer: &mut dyn FnMut(K, V),
    ) {
        let directory = GeyserImpl::instance()
            .config_folder()
            .join("custom_mappings");
        Self::load_custom_mappings_from_directory(mapping_type, &directory, consumer);
    }

    pub(crate) fn load_custom_mappings_from_directory<K, V>(
        mapping_type: &MappingsType<K, V>,
        directory: &Path,
        consumer: &mut dyn FnMut(K, V),
    ) {
        if !Self::ensure_mappings_directory(directory) {
            return;
        }

        for file in Self::get_custom_mappings_files(directory) {
            Self::read_custom_mappings(mapping_type, &file, consumer);
        }
    }

    fn get_custom_mappings_files(directory: &Path) -> Vec<PathBuf> {
        let mut files = Vec::new();
        Self::collect_json_files(directory, &mut files);
        files
    }

    fn collect_json_files(directory: &Path, files: &mut Vec<PathBuf>) {
        let entries = match fs::read_dir(directory) {
            Ok(entries) => entries,
            Err(error) => {
                GeyserImpl::instance().logger().error(&format!(
                    "Failed to gather custom mappings files in directory {}: {error}",
                    directory.display()
                ));
                return;
            }
        };

        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                Self::collect_json_files(&path, files);
            } else if path.to_string_lossy().ends_with(".json") {
                files.push(path);
            }
        }
    }

    fn ensure_mappings_directory(directory: &Path) -> bool {
        if directory.exists() {
            return true;
        }

        match fs::create_dir_all(directory) {
            Ok(()) => true,
            Err(error) => {
                GeyserImpl::instance()
                    .logger()
                    .error(&format!("Failed to create mappings directory: {error}"));
                false
            }
        }
    }

    fn read_custom_mappings<K, V>(
        mapping_type: &MappingsType<K, V>,
        file: &Path,
        consumer: &mut dyn FnMut(K, V),
    ) {
        let Some(root) = Self::get_mappings_root(file) else {
            return;
        };
        let Some(mappings) = root.get(mapping_type.name()) else {
            return;
        };
        let Some(mappings) = mappings.as_object() else {
            GeyserImpl::instance().logger().error(&format!(
                "Mappings file {} has an invalid {} mappings definition",
                file.display(),
                mapping_type.name()
            ));
            return;
        };

        let Some(format_version) = root.get("format_version").and_then(format_version) else {
            GeyserImpl::instance()
                .logger()
                .error(&format!("Mappings file {} has an invalid format version", file.display()));
            return;
        };
        let Some(reader) = mapping_type.reader(format_version) else {
            GeyserImpl::instance().logger().error(&format!(
                "Mappings file {} has an unsupported format version ({format_version}) for {} mappings",
                file.display(),
                mapping_type.name()
            ));
            return;
        };
        reader.read(file, mappings, consumer);
    }

    fn get_mappings_root(file: &Path) -> Option<JsonMap<String, JsonValue>> {
        let content = match fs::read_to_string(file) {
            Ok(content) => content,
            Err(error) => {
                GeyserImpl::instance()
                    .logger()
                    .error(&format!("Failed to read custom mapping file {}: {error}", file.display()));
                return None;
            }
        };
        let root = match serde_json::from_str::<JsonValue>(&without_comments(&content)) {
            Ok(JsonValue::Object(root)) => root,
            Ok(_) => {
                GeyserImpl::instance()
                    .logger()
                    .error(&format!("Mappings file {} root is not an object", file.display()));
                return None;
            }
            Err(error) => {
                GeyserImpl::instance()
                    .logger()
                    .error(&format!("Failed to read custom mapping file {}: {error}", file.display()));
                return None;
            }
        };

        if !root.contains_key("format_version") {
            GeyserImpl::instance()
                .logger()
                .error(&format!("Mappings file {} is missing the format version field!", file.display()));
            return None;
        }
        Some(root)
    }
}

/// Java also takes texts and numbers with decimal places here
fn format_version(version: &JsonValue) -> Option<i32> {
    match version {
        JsonValue::Number(number) => number.as_f64().map(|version| version as i32),
        JsonValue::String(version) => version.parse().ok(),
        _ => None,
    }
}

/// Java's JSON reader is lenient, so mappings files can have comments. The line breaks are kept,
/// which makes the lines in error messages the ones of the file.
fn without_comments(json: &str) -> String {
    let mut json = json.strip_prefix('\u{feff}').unwrap_or(json);
    let mut output = String::with_capacity(json.len());
    while let Some(next) = json.chars().next() {
        let is_block = json.starts_with("/*");
        let length = if next == '"' {
            string_length(json)
        } else if is_block {
            json[2..].find("*/").map_or(json.len(), |end| end + 4)
        } else if next == '#' || json.starts_with("//") {
            json.find('\n').unwrap_or(json.len())
        } else {
            next.len_utf8()
        };
        let (part, rest) = json.split_at(length);
        if is_block {
            output.extend(part.chars().filter(|char| *char == '\n'));
        } else if next == '"' || length == next.len_utf8() && next != '#' {
            output.push_str(part);
        }
        json = rest;
    }
    output
}

/// How long the string at the start is, with its quotes
fn string_length(json: &str) -> usize {
    let mut is_escaped = false;
    for (index, char) in json.char_indices().skip(1) {
        match char {
            _ if is_escaped => is_escaped = false,
            '\\' => is_escaped = true,
            '"' => return index + 1,
            _ => {}
        }
    }
    json.len()
}

#[cfg(test)]
mod tests {
    use super::{format_version, without_comments, MappingsConfigReader};
    use crate::registry::mappings::{MappingsReader, MappingsType};
    use serde_json::{Map as JsonMap, Value as JsonValue};
    use std::collections::HashMap;
    use std::fs;
    use std::path::Path;

    struct RecordingReader;

    impl MappingsReader<String, String> for RecordingReader {
        fn read(&self, _file: &Path, mappings: &JsonMap<String, JsonValue>, consumer: &mut dyn FnMut(String, String)) {
            for (key, value) in mappings {
                consumer(key.clone(), value.as_str().unwrap().to_string());
            }
        }
    }

    #[test]
    fn comments_are_ignored() {
        let json = "\u{feff}// first\n{ # second\n \"a//b\": \"#1 \\\" /* no */\", /* more\n lines */ \"ä\": 1 } //";
        let value: JsonValue = serde_json::from_str(&without_comments(json)).unwrap();
        assert_eq!(value, serde_json::json!({ "a//b": "#1 \" /* no */", "ä": 1 }));
        assert_eq!(without_comments(json).lines().count(), 4);
    }

    #[test]
    fn format_versions_are_numbers_or_texts() {
        let version = |json: &str| format_version(&serde_json::from_str(json).unwrap());
        assert_eq!([version("2"), version("2.0"), version("\"2\"")], [Some(2); 3]);
        assert_eq!([version("true"), version("\"new\"")], [None; 2]);
    }

    #[test]
    fn recursively_loads_only_the_requested_mapping_section() {
        let directory = std::env::temp_dir().join(format!("geyserite-mappings-{}", std::process::id()));
        let nested = directory.join("nested");
        fs::create_dir_all(&nested).unwrap();
        fs::write(
            nested.join("mappings.json"),
            r#"{"format_version":1,"blocks":{"minecraft:stone":"stone"},"items":{"minecraft:stick":"stick"}}"#,
        )
        .unwrap();

        let mut readers: HashMap<i32, Box<dyn MappingsReader<String, String>>> = HashMap::new();
        readers.insert(1, Box::new(RecordingReader));
        let mapping_type = MappingsType::new("blocks", readers);
        let mut received = Vec::new();
        MappingsConfigReader::load_custom_mappings_from_directory(&mapping_type, &directory, &mut |key, value| {
            received.push((key, value));
        });

        assert_eq!(received, vec![("minecraft:stone".to_string(), "stone".to_string())]);
        fs::remove_dir_all(directory).unwrap();
    }
}
