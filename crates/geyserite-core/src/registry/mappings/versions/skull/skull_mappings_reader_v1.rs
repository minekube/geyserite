//! Ported from: org/geysermc/geyser/registry/mappings/versions/skull/SkullMappingsReader_v1.java

use std::path::Path;

use geyserite_api::event::lifecycle::SkullTextureType;
use serde_json::{Map, Value};

use crate::registry::mappings::MappingsReader;

/// Reads `skulls` mappings with `format_version: 1`
pub struct SkullMappingsReaderV1;

impl MappingsReader<SkullTextureType, Vec<String>> for SkullMappingsReaderV1 {
    fn read(
        &self,
        file: &Path,
        mappings: &Map<String, Value>,
        consumer: &mut dyn FnMut(SkullTextureType, Vec<String>),
    ) {
        for (key, value) in mappings {
            match texture_type(key).and_then(|it| Ok((it, textures(value)?))) {
                Ok((texture_type, textures)) => consumer(texture_type, textures),
                Err(error) => tracing::error!(
                    "Error reading skull mappings for {key} in custom mappings file {}: {error}",
                    file.display()
                ),
            }
        }
    }
}

fn texture_type(key: &str) -> Result<SkullTextureType, String> {
    Ok(match key.to_uppercase().as_str() {
        "USERNAME" => SkullTextureType::Username,
        "UUID" => SkullTextureType::Uuid,
        "PROFILE" => SkullTextureType::Profile,
        "SKIN_HASH" => SkullTextureType::SkinHash,
        _ => return Err("it must be one of [username, uuid, profile, skin_hash]".to_string()),
    })
}

fn textures(value: &Value) -> Result<Vec<String>, String> {
    let list = value.as_array().ok_or("it's not an array")?;
    let texture = |(index, texture): (usize, &Value)| match texture {
        Value::String(texture) if !texture.is_empty() => Ok(texture.clone()),
        Value::Number(texture) => Ok(texture.to_string()),
        _ => Err(format!("object {index} must be a string that is not empty")),
    };
    list.iter().enumerate().map(texture).collect()
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::registry::mappings::mappings_config_reader::MappingsConfigReader;
    use crate::registry::mappings::MappingsType;

    fn read(json: &str) -> HashMap<SkullTextureType, Vec<String>> {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("custom-skulls.json"), json).unwrap();
        let mut found = HashMap::new();
        MappingsConfigReader::load_custom_mappings_from_directory(
            &MappingsType::skulls(),
            folder.path(),
            &mut |texture_type, textures| {
                found.insert(texture_type, textures);
            },
        );
        found
    }

    /// Ported from: `CustomSkullsLoaderTest.readMappings`
    #[test]
    fn read_mappings() {
        let found = read(include_str!("test_custom_skulls.json"));
        assert_eq!(found[&SkullTextureType::Username], ["GeyserMC"]);
        assert_eq!(found[&SkullTextureType::Uuid], ["8b8d8e8f-2759-47c6-acb5-5827de8a72b8"]);
        assert!(found[&SkullTextureType::Profile][0].starts_with("ewogICJ0aW1lc3RhbXAiIDog"));
        assert_eq!(
            found[&SkullTextureType::SkinHash],
            ["a90790c57e181ed13aded14c47ee2f7c8de3533e017ba957af7bdf9df1bde94f"]
        );
    }

    #[test]
    fn a_wrong_entry_does_not_stop_the_others() {
        let found = read(
            r#"{"format_version": 1, "skulls": {
                "username": "GeyserMC", "uuid": [""], "color": ["red"], "SKIN_HASH": ["ab"]
            }}"#,
        );
        assert_eq!(found, HashMap::from([(SkullTextureType::SkinHash, vec!["ab".to_string()])]));
    }
}
