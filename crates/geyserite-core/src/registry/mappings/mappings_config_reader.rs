//! Finds the mappings files of the server owner
//!
//! Ported from: org/geysermc/geyser/registry/mappings/MappingsConfigReader.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/mappings/MappingsConfigReader.java

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};
use uuid::Uuid;

use super::mappings_reader::{Consumer, Context};
use super::util::node_reader::{self, MappingResult, Node};
use super::MappingsType;
use crate::util::lenient_json;
use crate::GeyserImpl;

/// What a file says about all of its mappings
pub const OPTIONS_KEY: &str = "options";

pub struct MappingsConfigReader;

impl MappingsConfigReader {
    /// Loads the mappings of one type from every JSON file below `custom_mappings`
    pub fn load_custom_mappings_from_json<K, V>(
        mapping_type: &MappingsType<K, V>,
        consumer: Consumer<'_, K, V>,
    ) {
        let directory = GeyserImpl::instance().config_folder().join("custom_mappings");
        Self::load_custom_mappings_from_directory(mapping_type, &directory, consumer);
    }

    pub(crate) fn load_custom_mappings_from_directory<K, V>(
        mapping_type: &MappingsType<K, V>,
        directory: &Path,
        consumer: Consumer<'_, K, V>,
    ) {
        // Does nothing if it is there already
        if let Err(error) = fs::create_dir_all(directory) {
            tracing::error!("Failed to create mappings directory: {error}");
            return;
        }
        let mut files = Vec::new();
        if let Err(error) = collect_json_files(directory, &mut files) {
            tracing::error!(
                "Failed to gather custom mappings files in directory {}: {error}",
                directory.display()
            );
            return;
        }
        // The same files have to give the same result everywhere
        files.sort_unstable();
        for file in files {
            Self::read_custom_mappings(mapping_type, &file, consumer);
        }
    }

    /// Reads one file. If it is broken, only that file is skipped.
    fn read_custom_mappings<K, V>(
        mapping_type: &MappingsType<K, V>,
        file: &Path,
        consumer: Consumer<'_, K, V>,
    ) {
        let name = mapping_type.name();
        let path = file.display();
        let root = match mappings_root(file) {
            Ok(root) => root,
            Err(error) => {
                tracing::error!("Failed to read custom mapping file: {path}: {error}");
                return;
            }
        };
        let Some(version) = root.get("format_version") else {
            tracing::error!("Mappings file {path} is missing the format version field!");
            return;
        };
        let Some(mappings) = root.get(name) else { return };
        let Value::Object(mappings) = mappings else {
            tracing::error!("Mappings file {path} has an invalid {name} mappings definition");
            return;
        };
        let Some(version) = format_version(version) else {
            tracing::error!("Mappings file {path} has an invalid format version ({version})");
            return;
        };
        let Some(reader) = mapping_type.reader(version) else {
            tracing::error!(
                "Mappings file {path} has an unsupported format version ({version}) for {name} mappings"
            );
            return;
        };
        let pack_uuid = match pack_uuid(&root) {
            Ok(pack_uuid) => pack_uuid,
            Err(error) => {
                tracing::error!("Error reading {OPTIONS_KEY} in mappings file: {path}, skipping it! {error}");
                return;
            }
        };
        let mut log = |error| tracing::error!("Error occurred whilst reading mappings in {path}: {error}");
        reader.read(&mut Context::new(mappings, pack_uuid, consumer, &mut log));
    }
}

fn collect_json_files(directory: &Path, files: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let path = entry.path();
        // Like Java, this doesn't follow links to other folders
        if entry.file_type()?.is_dir() {
            collect_json_files(&path, files)?;
        } else if path.to_string_lossy().ends_with(".json") {
            files.push(path);
        }
    }
    Ok(())
}

fn mappings_root(file: &Path) -> Result<Map<String, Value>, String> {
    let content = fs::read(file).map_err(|error| error.to_string())?;
    match lenient_json::parse(&String::from_utf8_lossy(&content))? {
        Value::Object(root) => Ok(root),
        _ => Err("it is not a JSON object!".to_string()),
    }
}

fn pack_uuid(root: &Map<String, Value>) -> MappingResult<Option<Uuid>> {
    let Some(options) = root.get(OPTIONS_KEY) else { return Ok(None) };
    Node::new(options, "mapping options").required("pack_uuid", node_reader::uuid).map(Some)
}

/// Java also takes texts and numbers with decimal places here
fn format_version(version: &Value) -> Option<i32> {
    match version {
        Value::Number(number) => number.as_f64().map(|version| version as i32),
        Value::String(version) => version.parse().ok(),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use geyserite_api::event::lifecycle::SkullTextureType;

    use super::*;
    use crate::registry::mappings::MappingsReader;

    /// Loads files with these names and contents, in a folder of their own
    fn load<K, V>(mapping_type: &MappingsType<K, V>, files: &[(&str, &str)]) -> Vec<(K, V)> {
        let folder = tempfile::tempdir().unwrap();
        for (name, content) in files {
            let file = folder.path().join(name);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, content).unwrap();
        }
        let mut found = Vec::new();
        let mut consumer = |key, value| {
            found.push((key, value));
            Ok(())
        };
        MappingsConfigReader::load_custom_mappings_from_directory(mapping_type, folder.path(), &mut consumer);
        found
    }

    /// Keeps the text of a mapping and the pack of its file
    struct RecordingReader;

    impl MappingsReader<String, (String, Option<Uuid>)> for RecordingReader {
        fn read(&self, context: &mut Context<'_, String, (String, Option<Uuid>)>) {
            for (key, value) in context.sorted_mappings() {
                let value = (value.as_str().unwrap().to_string(), context.pack_uuid);
                context.accept(key.clone(), value).unwrap();
            }
        }
    }

    /// Keeps the mappings as they are
    struct ValueReader;

    impl MappingsReader<String, Value> for ValueReader {
        fn read(&self, context: &mut Context<'_, String, Value>) {
            for (key, value) in context.sorted_mappings() {
                context.accept(key.clone(), value.clone()).unwrap();
            }
        }
    }

    fn recorded() -> MappingsType<String, (String, Option<Uuid>)> {
        MappingsType::new("blocks", [(1, Box::new(RecordingReader) as _)])
    }

    /// Ported from: `MappingsConfigReaderTest.invalidFileIsSkipped`
    #[test]
    fn an_invalid_file_is_skipped() {
        for content in [
            r#"{ "format_version": 1, "skulls": {"#,
            "[]",
            "",
            r#"{ "format_version": "one", "skulls": {} }"#,
            r#"{ "format_version": {}, "skulls": {} }"#,
        ] {
            assert!(load(&MappingsType::skulls(), &[("invalid.json", content)]).is_empty(), "{content}");
        }
    }

    /// Ported from: `MappingsConfigReaderTest.invalidFileDoesNotStopOtherFiles`
    #[test]
    fn an_invalid_file_does_not_stop_others() {
        let files = [
            ("invalid.json", r#"{ "format_version": 1, "skulls": {"#),
            ("valid.json", include_str!("versions/skull/test_custom_skulls.json")),
        ];
        let found = load(&MappingsType::skulls(), &files);
        let names = found.iter().find(|(kind, _)| *kind == SkullTextureType::Username);
        assert_eq!(names.unwrap().1[0], "GeyserMC");
    }

    #[test]
    fn files_and_their_mappings_are_read_in_order() {
        let files = [
            ("nested/c.json", r#"{"format_version": 1, "blocks": {"5": "", "4": ""}}"#),
            ("b.json", r#"{"format_version": 1, "blocks": {"3": ""}, "items": {"minecraft:stick": ""}}"#),
            ("a.json", r#"{"format_version": 1, "blocks": {"2": "", "1": ""}}"#),
            ("a.txt", r#"{"format_version": 1, "blocks": {"0": ""}}"#),
        ];
        let keys: Vec<_> = load(&recorded(), &files).into_iter().map(|(key, _)| key).collect();
        assert_eq!(keys, ["1", "2", "3", "4", "5"]);
    }

    #[test]
    fn a_file_can_name_its_resource_pack() {
        let read = |options: &str| {
            let content = format!(r#"{{"format_version": 1, "blocks": {{"a": "b"}}{options}}}"#);
            load(&recorded(), &[("a.json", &content)]).pop().map(|(_, (_, pack))| pack)
        };
        let uuid = "01234567-89ab-cdef-0123-456789abcdef";
        assert_eq!(read(""), Some(None));
        let options = format!(r#", "options": {{"pack_uuid": "{uuid}"}}"#);
        assert_eq!(read(&options), Some(Some(uuid.parse().unwrap())));
        // The whole file is skipped if they are wrong
        for options in ["{}", "[]", r#"{"pack_uuid": "pack"}"#, r#"{"pack_uuid": ""}"#] {
            assert_eq!(read(&format!(r#", "options": {options}"#)), None, "{options}");
        }
    }

    /// Server owners write these by hand
    #[test]
    fn files_are_read_as_leniently_as_in_java() {
        let items = |list: &str| {
            let content = format!(r#"{{"format_version": 1, "items": {{"minecraft:stick": {list}}}}}"#);
            let mapping_type = MappingsType::new("items", [(1, Box::new(ValueReader) as _)]);
            load(&mapping_type, &[("a.json", &content)]).pop().map(|(_, value)| value)
        };
        let both = serde_json::json!([{ "name": "a" }, { "name": "b" }, null]);
        assert_eq!(items(r#"[{"name": "a"}, {"name": "b"},]"#), Some(both.clone()));
        assert_eq!(items("[{'name': 'a'}; {name: b}; /* no more */]"), Some(both));
        assert_eq!(items(r#"[{"name": "a",}]"#), None);
    }

    #[test]
    fn a_file_does_not_have_to_be_utf_8() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("windows.json");
        fs::write(&file, b"{\"a\": \"caf\xe9\"}").unwrap();
        assert_eq!(mappings_root(&file).unwrap()["a"], "caf\u{fffd}");
    }

    #[test]
    fn format_versions_are_numbers_or_texts() {
        let version = |json: &str| format_version(&serde_json::from_str(json).unwrap());
        assert_eq!([version("2"), version("2.0"), version("\"2\"")], [Some(2); 3]);
        assert_eq!([version("true"), version("\"new\"")], [None; 2]);
    }
}
