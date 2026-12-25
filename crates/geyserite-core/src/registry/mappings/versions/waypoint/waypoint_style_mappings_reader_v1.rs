//! Version 1 custom waypoint-style mappings reader.
//!
//! Ported from: org.geysermc.geyser.registry.mappings.versions.waypoint.WaypointStyleMappingsReader_v1.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/mappings/versions/waypoint/WaypointStyleMappingsReader_v1.java

use std::sync::Arc;

use geyserite_api::{CustomWaypointStyle, Identifier, VanillaWaypointStyle};
use serde_json::Value as JsonValue;

use crate::registry::mappings::mappings_reader::{Context, MappingsReader};
use crate::registry::mappings::util::node_reader::{self, Node};

/// Reads `waypoint_styles` mappings with `format_version: 1`.
pub struct WaypointStyleMappingsReaderV1;

impl MappingsReader<Identifier, Arc<dyn CustomWaypointStyle>> for WaypointStyleMappingsReaderV1 {
    fn read(&self, context: &mut Context<'_, Identifier, Arc<dyn CustomWaypointStyle>>) {
        for (key, value) in context.sorted_mappings() {
            if !value.is_object() {
                context.report_error(format!("waypoint style {key} was not an object!"));
                continue;
            }
            let result = Self::read_entry(key, value)
                .and_then(|(identifier, style)| context.accept(identifier, Arc::new(style)));
            if let Err(error) = result {
                context.report_error(format!("failed to read waypoint style {key}: {error}"));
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
    use crate::registry::mappings::mappings_reader::read_all;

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
        let mappings = serde_json::json!({
            "example:empty": {"sprites": []},
            "example:list": [],
            "example:range": {"near_distance": 20, "far_distance": 10, "sprites": ["x"]},
            "example:style": {"sprites": ["x"]}
        });
        let (styles, errors) = read_all(&WaypointStyleMappingsReaderV1, &mappings);
        assert_eq!(styles.len(), 1);
        assert_eq!(errors.len(), 3);
        assert_eq!(errors[1], "waypoint style example:list was not an object!");
    }
}
