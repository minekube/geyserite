//! Java Edition dimension information
//!
//! Ported from: org/geysermc/geyser/level/JavaDimension.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/JavaDimension.java

use nbtx::Value;
use crate::session::cache::registry::RegistryEntryContext;
use super::bedrock_dimension::{self, NETHER_IDENTIFIER};

/// Represents the information we store from the current Java dimension
///
/// Ported from: org/geysermc/geyser/level/JavaDimension.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/JavaDimension.java
///
/// NOTE: as of upstream commit ee8e3d5c0 (26.1), this is a `RegistryEntryContext`-based reader
/// for the `minecraft:dimension_type` registry - matching Java's `RegistryCache.register(
/// JavaRegistries.DIMENSION_TYPE, JavaDimension::read)`. In this port, `minecraft:dimension_type`
/// registry data is actually parsed by the hand-rolled, independently-typed
/// `crate::session::cache::DimensionType` / `parse_dimension_type` in
/// `translator/protocol/java/registry_data.rs` (the struct the live session actually reads via
/// `RegistryCache::dimension()`); this `JavaDimension` type is not currently wired into that
/// path. It's kept in sync with the upstream Java record/reader here (including the `default_clock`
/// field and `effects`->`skybox` rename below) for reference and in case a future refactor
/// consolidates the two.
#[derive(Debug, Clone)]
pub struct JavaDimension {
    /// Minimum Y coordinate
    pub min_y: i32,
    /// Height of the dimension
    pub height: i32,
    /// Whether piglins and hoglins are safe from conversion in this dimension.
    /// This controls if they have the shaking effect applied in the dimension.
    pub piglin_safe: bool,
    /// If this dimension is ultrawarm.
    /// Used when calculating movement in lava for client-side vehicles.
    pub ultrawarm: bool,
    /// The Bedrock dimension ID of this dimension.
    /// As a Java dimension can be null in some login cases (e.g. GeyserConnect),
    /// make sure the player is logged in before utilizing this field.
    pub bedrock_id: i32,
    /// Whether this dimension behaves like the Nether
    pub is_nether_like: bool,
    /// The resource key (e.g. `"minecraft:overworld"`) of this dimension's default clock, or
    /// `None` if the dimension doesn't declare one.
    ///
    /// Added in upstream commit ee8e3d5c0 (26.1) as part of Minecraft's client-side clock
    /// rework (arbitrary server-defined per-dimension clocks, not just the day-night cycle).
    /// `JavaSetTimeTranslator` uses this to pick which entry of
    /// `ClientboundSetTimePacket.getClockUpdates()` corresponds to "the" clock Bedrock should
    /// display for the player's current dimension.
    pub default_clock: Option<String>,
}

impl JavaDimension {
    /// Read dimension information from a registry entry
    ///
    /// # Errors
    /// Returns an error if the dimension data is invalid (minY or height not multiples of 16)
    pub fn read(entry: &RegistryEntryContext) -> Result<Self, String> {
        let dimension = entry.data();

        // Extract compound data
        let compound = dimension
            .as_compound()
            .ok_or_else(|| "Dimension data is not a compound".to_string())?;

        let min_y = compound
            .get("min_y")
            .and_then(|v| v.as_int())
            .copied()
            .ok_or_else(|| "Missing min_y field".to_string())?;

        let height = compound
            .get("height")
            .and_then(|v| v.as_int())
            .copied()
            .ok_or_else(|| "Missing height field".to_string())?;
        // Logical height can be ignored probably - seems to be for artificial limits like the Nether.

        // Set if piglins/hoglins should shake
        let piglin_safe = compound
            .get("piglin_safe")
            .and_then(|v| match v {
                Value::Byte(b) => Some(*b != 0),
                _ => None,
            })
            .unwrap_or(false);

        // Entities in lava move faster in ultrawarm dimensions
        let ultrawarm = compound
            .get("ultrawarm")
            .and_then(|v| match v {
                Value::Byte(b) => Some(*b != 0),
                _ => None,
            })
            .unwrap_or(false);

        // Note: coordinate_scale was removed in upstream f90c6642e
        // 25w36a (1.21.9 / 1.21.111) changed world borders to be dimension based
        // so the coordinate scale division is no longer needed

        let is_nether_like;
        // Cache the Bedrock version of this dimension, and base it off the ID - THE ID CAN CHANGE!!!
        // https://github.com/GeyserMC/Geyser/issues/4837
        let bedrock_id;
        let id = entry.id();

        // Parse namespace from the id string (format: "namespace:path")
        let namespace = id.split(':').next().unwrap_or("minecraft");

        if namespace == "minecraft" {
            bedrock_id = java_to_bedrock(id);
            is_nether_like = id == NETHER_IDENTIFIER;
        } else {
            // The "skybox" field gives us a clue on how this (custom) dimension is supposed to
            // look like. As of upstream commit ee8e3d5c0 (26.1) this replaced the old "effects"
            // field (a raw resource location like "minecraft:the_nether", matched directly
            // against `NETHER_IDENTIFIER`) with an enum-like string ("none"/"end"/anything else)
            // that maps to a skybox identifier - see `JavaDimension.java`'s `read()`.
            let skybox = compound
                .get("skybox")
                .and_then(|v| v.as_string())
                .map(|s| s.as_str())
                .unwrap_or("");
            let skybox_id = match skybox {
                "none" => "minecraft:the_nether",
                "end" => "minecraft:the_end",
                _ => "minecraft:overworld",
            };
            bedrock_id = java_to_bedrock(skybox_id);
            is_nether_like = skybox_id == NETHER_IDENTIFIER;
        }

        // The dimension's default clock (e.g. "minecraft:overworld"), used by
        // `JavaSetTimeTranslator` to pick which `ClockNetworkState` entry in
        // `ClientboundSetTimePacket.getClockUpdates()` applies to this dimension. Java parses
        // this as a `Key` and treats an invalid/malformed key the same as absent
        // (`MinecraftKey.nullableKey` catching `InvalidKeyException`); a plain resource-location
        // string is sufficient here since this port's registry lookups key on strings directly.
        let default_clock = compound
            .get("default_clock")
            .and_then(|v| v.as_string())
            .filter(|s| !s.is_empty())
            .cloned();

        if min_y % 16 != 0 {
            return Err("Minimum Y must be a multiple of 16!".to_string());
        }
        if height % 16 != 0 {
            return Err("Height must be a multiple of 16!".to_string());
        }

        Ok(JavaDimension {
            min_y,
            height,
            piglin_safe,
            ultrawarm,
            bedrock_id,
            is_nether_like,
            default_clock,
        })
    }
}

/// Convert a Java dimension identifier to a Bedrock dimension ID
///
/// Ported from: org/geysermc/geyser/util/DimensionUtils.java#javaToBedrock(String)
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/DimensionUtils.java
fn java_to_bedrock(java_dimension: &str) -> i32 {
    match java_dimension {
        NETHER_IDENTIFIER => bedrock_dimension::bedrock_nether_id(),
        "minecraft:the_end" => bedrock_dimension::END_ID,
        _ => bedrock_dimension::OVERWORLD_ID,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use geyserite_api::util::Identifier;
    use geyserite_protocol_java::packets::clientbound::RegistryEntry;
    use std::collections::HashMap;

    fn compound(fields: Vec<(&str, Value)>) -> Value {
        Value::Compound(fields.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    }

    fn read_entry(id: &str, data: Value) -> Result<JavaDimension, String> {
        let entry = RegistryEntry { id: id.to_string(), data: Some(data) };
        let key_id_map: HashMap<Identifier, i32> = HashMap::new();
        let context = RegistryEntryContext::new(&entry, &key_id_map, None);
        JavaDimension::read(&context)
    }

    #[test]
    fn test_vanilla_overworld_ignores_skybox_field() {
        let dim = read_entry(
            "minecraft:overworld",
            compound(vec![
                ("min_y", Value::Int(-64)),
                ("height", Value::Int(384)),
                ("piglin_safe", Value::Byte(0)),
                ("ultrawarm", Value::Byte(0)),
            ]),
        )
        .expect("valid dimension");

        assert_eq!(dim.bedrock_id, bedrock_dimension::OVERWORLD_ID);
        assert!(!dim.is_nether_like);
        assert_eq!(dim.default_clock, None);
    }

    #[test]
    fn test_vanilla_nether_is_nether_like() {
        let dim = read_entry(
            "minecraft:the_nether",
            compound(vec![
                ("min_y", Value::Int(0)),
                ("height", Value::Int(256)),
                ("piglin_safe", Value::Byte(1)),
                ("ultrawarm", Value::Byte(1)),
            ]),
        )
        .expect("valid dimension");

        assert_eq!(dim.bedrock_id, bedrock_dimension::bedrock_nether_id());
        assert!(dim.is_nether_like);
    }

    #[test]
    fn test_custom_dimension_skybox_none_maps_to_nether() {
        // Matches Java: `case "none" -> "minecraft:the_nether"`.
        let dim = read_entry(
            "custom:mydim",
            compound(vec![
                ("min_y", Value::Int(0)),
                ("height", Value::Int(256)),
                ("piglin_safe", Value::Byte(0)),
                ("ultrawarm", Value::Byte(0)),
                ("skybox", Value::String("none".to_string())),
            ]),
        )
        .expect("valid dimension");

        assert_eq!(dim.bedrock_id, bedrock_dimension::bedrock_nether_id());
        assert!(dim.is_nether_like);
    }

    #[test]
    fn test_custom_dimension_skybox_end_maps_to_end() {
        let dim = read_entry(
            "custom:mydim",
            compound(vec![
                ("min_y", Value::Int(0)),
                ("height", Value::Int(256)),
                ("piglin_safe", Value::Byte(0)),
                ("ultrawarm", Value::Byte(0)),
                ("skybox", Value::String("end".to_string())),
            ]),
        )
        .expect("valid dimension");

        assert_eq!(dim.bedrock_id, bedrock_dimension::END_ID);
        assert!(!dim.is_nether_like);
    }

    #[test]
    fn test_custom_dimension_unknown_skybox_defaults_to_overworld() {
        // Matches Java: `default -> "minecraft:overworld"` (covers "overworld", missing field,
        // and any other unrecognized value).
        let dim = read_entry(
            "custom:mydim",
            compound(vec![
                ("min_y", Value::Int(0)),
                ("height", Value::Int(256)),
                ("piglin_safe", Value::Byte(0)),
                ("ultrawarm", Value::Byte(0)),
                ("skybox", Value::String("overworld".to_string())),
            ]),
        )
        .expect("valid dimension");

        assert_eq!(dim.bedrock_id, bedrock_dimension::OVERWORLD_ID);
        assert!(!dim.is_nether_like);
    }

    #[test]
    fn test_custom_dimension_missing_skybox_defaults_to_overworld() {
        let dim = read_entry(
            "custom:mydim",
            compound(vec![
                ("min_y", Value::Int(0)),
                ("height", Value::Int(256)),
                ("piglin_safe", Value::Byte(0)),
                ("ultrawarm", Value::Byte(0)),
            ]),
        )
        .expect("valid dimension");

        assert_eq!(dim.bedrock_id, bedrock_dimension::OVERWORLD_ID);
    }

    #[test]
    fn test_default_clock_present() {
        let dim = read_entry(
            "minecraft:overworld",
            compound(vec![
                ("min_y", Value::Int(-64)),
                ("height", Value::Int(384)),
                ("piglin_safe", Value::Byte(0)),
                ("ultrawarm", Value::Byte(0)),
                ("default_clock", Value::String("minecraft:overworld".to_string())),
            ]),
        )
        .expect("valid dimension");

        assert_eq!(dim.default_clock, Some("minecraft:overworld".to_string()));
    }

    #[test]
    fn test_default_clock_missing_is_none() {
        let dim = read_entry(
            "minecraft:overworld",
            compound(vec![
                ("min_y", Value::Int(-64)),
                ("height", Value::Int(384)),
                ("piglin_safe", Value::Byte(0)),
                ("ultrawarm", Value::Byte(0)),
            ]),
        )
        .expect("valid dimension");

        assert_eq!(dim.default_clock, None);
    }

    #[test]
    fn test_default_clock_empty_string_treated_as_absent() {
        // Java treats an unparseable/invalid key the same as absent
        // (`MinecraftKey.nullableKey` catching `InvalidKeyException`); an empty string can't be
        // a valid resource key either, so this port folds it into `None` too.
        let dim = read_entry(
            "minecraft:overworld",
            compound(vec![
                ("min_y", Value::Int(-64)),
                ("height", Value::Int(384)),
                ("piglin_safe", Value::Byte(0)),
                ("ultrawarm", Value::Byte(0)),
                ("default_clock", Value::String(String::new())),
            ]),
        )
        .expect("valid dimension");

        assert_eq!(dim.default_clock, None);
    }

    #[test]
    fn test_min_y_not_multiple_of_16_errors() {
        let result = read_entry(
            "minecraft:overworld",
            compound(vec![
                ("min_y", Value::Int(-63)),
                ("height", Value::Int(384)),
            ]),
        );
        assert!(result.is_err());
    }
}
