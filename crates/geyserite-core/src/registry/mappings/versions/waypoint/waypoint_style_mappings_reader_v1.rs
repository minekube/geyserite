//! Version 1 custom waypoint-style mappings reader.
//!
//! Ported from: org.geysermc.geyser.registry.mappings.versions.waypoint.WaypointStyleMappingsReader_v1.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/mappings/versions/waypoint/WaypointStyleMappingsReader_v1.java

use std::path::Path;
use std::sync::Arc;

use geyserite_api::{CustomWaypointStyle, Identifier, VanillaWaypointStyle};
use serde_json::{Map as JsonMap, Value as JsonValue};

use crate::registry::mappings::util::node_reader::{self, Node};
use crate::registry::mappings::MappingsReader;
use crate::GeyserImpl;

/// Reads `waypoint_styles` mappings with `format_version: 1`.
pub struct WaypointStyleMappingsReaderV1;

impl MappingsReader<Identifier, Arc<dyn CustomWaypointStyle>> for WaypointStyleMappingsReaderV1 {
    fn read(
        &self,
        file: &Path,
        mappings: &JsonMap<String, JsonValue>,
        consumer: &mut dyn FnMut(Identifier, Arc<dyn CustomWaypointStyle>),
    ) {
        for (key, value) in mappings {
            let parsed = Self::read_entry(key, value);
            match parsed {
                Ok((identifier, style)) => consumer(identifier, Arc::new(style)),
                Err(error) => GeyserImpl::instance().logger().error(&format!(
                    "Error reading waypoint style {key} in custom mappings file {}: {error}",
                    file.display()
                )),
            }
        }
    }
}

impl WaypointStyleMappingsReaderV1 {
    fn read_entry(key: &str, value: &JsonValue) -> Result<(Identifier, VanillaWaypointStyle), String> {
        let identifier = Identifier::parse(key).map_err(|error| error.to_string())?;
        let node = Node::new(value, format!("waypoint style {identifier}"));
        let read = || {
            let near_distance = node.optional("near_distance", node_reader::non_negative_int)?.unwrap_or(128);
            let far_distance = node.optional("far_distance", node_reader::non_negative_int)?.unwrap_or(332);
            let sprites = node
                .optional_array("sprites", node_reader::identifier)?
                .ok_or_else(|| node.error("reading key \"sprites\"", "key is required but was not present"))?;
            if sprites.is_empty() {
                return Err(node.error("reading custom waypoint style", "must have at least 1 sprite"));
            }
            Ok((near_distance, far_distance, sprites))
        };
        let (near_distance, far_distance, sprites) = read().map_err(|error| error.to_string())?;
        let textures = sprites
            .iter()
            .map(|sprite| format!("ui/{}/locator_bar_dot/{}", sprite.namespace(), sprite.path()))
            .collect();
        Ok((identifier, VanillaWaypointStyle::new(near_distance, far_distance, textures)?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_style_and_converts_sprite_identifiers_to_bedrock_paths() {
        let value = serde_json::json!({
            "near_distance": 10,
            "far_distance": 30,
            "sprites": ["example:near", "example:far"]
        });
        let (identifier, style) =
            WaypointStyleMappingsReaderV1::read_entry("example:style", &value).unwrap();
        assert_eq!(identifier.as_string(), "example:style");
        assert_eq!(
            style.texture_path(&identifier, 0.0),
            "ui/example/locator_bar_dot/near"
        );
        assert_eq!(
            style.texture_path(&identifier, 30.0),
            "ui/example/locator_bar_dot/far"
        );
    }

    #[test]
    fn numbers_are_read_as_in_the_other_mappings() {
        let near = |distance: serde_json::Value| {
            let value = serde_json::json!({ "near_distance": distance, "sprites": ["a", "b", "c"] });
            let (id, style) = WaypointStyleMappingsReaderV1::read_entry("example:style", &value)?;
            // 332 is far, everything in between has the second sprite
            Ok::<_, String>([127.0, 129.0].map(|distance| style.texture_path(&id, distance).to_string()))
        };
        let expected = Ok(["a", "b"].map(|sprite| format!("ui/minecraft/locator_bar_dot/{sprite}")));
        assert_eq!(near(serde_json::json!(128)), expected);
        assert_eq!(near(serde_json::json!("128")), expected);
        assert_eq!(near(serde_json::json!(128.0)), expected);
        let error = near(serde_json::json!(-1)).unwrap_err();
        assert!(error.contains("near_distance") && error.contains("example:style"), "{error}");
    }

    #[test]
    fn rejects_empty_sprites_and_invalid_ranges() {
        assert!(WaypointStyleMappingsReaderV1::read_entry(
            "example:empty",
            &serde_json::json!({"sprites": []}),
        )
        .is_err());
        assert!(WaypointStyleMappingsReaderV1::read_entry(
            "example:range",
            &serde_json::json!({"near_distance": 20, "far_distance": 10, "sprites": ["x"]}),
        )
        .is_err());
    }
}
