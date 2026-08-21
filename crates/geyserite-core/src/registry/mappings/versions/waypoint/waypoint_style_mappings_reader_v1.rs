//! Version 1 custom waypoint-style mappings reader.
//!
//! Ported from: org.geysermc.geyser.registry.mappings.versions.waypoint.WaypointStyleMappingsReader_v1.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/mappings/versions/waypoint/WaypointStyleMappingsReader_v1.java

use std::path::Path;
use std::sync::Arc;

use geyserite_api::{CustomWaypointStyle, Identifier};
use serde_json::{Map as JsonMap, Value as JsonValue};

use crate::registry::mappings::MappingsReader;
use crate::session::cache::VanillaWaypointStyle;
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
    fn read_entry(
        key: &str,
        value: &JsonValue,
    ) -> Result<(Identifier, VanillaWaypointStyle), String> {
        let identifier = Identifier::parse(key).map_err(|error| error.to_string())?;
        let object = value
            .as_object()
            .ok_or_else(|| format!("waypoint style {key} was not an object"))?;
        let near_distance = Self::non_negative_int(object, "near_distance", 128)?;
        let far_distance = Self::non_negative_int(object, "far_distance", 332)?;
        let sprites = object
            .get("sprites")
            .and_then(JsonValue::as_array)
            .ok_or_else(|| "sprites must be an array".to_string())?;
        if sprites.is_empty() {
            return Err("sprites must contain at least one identifier".to_string());
        }
        let textures = sprites
            .iter()
            .map(|sprite| {
                let sprite = sprite
                    .as_str()
                    .ok_or_else(|| "every sprite must be an identifier string".to_string())?;
                let sprite = Identifier::parse(sprite).map_err(|error| error.to_string())?;
                Ok(format!(
                    "ui/{}/locator_bar_dot/{}",
                    sprite.namespace(),
                    sprite.path()
                ))
            })
            .collect::<Result<Vec<_>, String>>()?;
        let style = VanillaWaypointStyle::new(near_distance, far_distance, textures)?;
        Ok((identifier, style))
    }

    fn non_negative_int(
        object: &JsonMap<String, JsonValue>,
        name: &str,
        default: i32,
    ) -> Result<i32, String> {
        let Some(value) = object.get(name) else {
            return Ok(default);
        };
        let value = value
            .as_i64()
            .ok_or_else(|| format!("{name} must be an integer"))?;
        if !(0..=i32::MAX as i64).contains(&value) {
            return Err(format!("{name} must be a non-negative 32-bit integer"));
        }
        Ok(value as i32)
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
