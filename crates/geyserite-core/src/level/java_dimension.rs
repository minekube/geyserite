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
    /// World coordinate scale for the world border
    pub world_coordinate_scale: f64,
    /// The Bedrock dimension ID of this dimension.
    /// As a Java dimension can be null in some login cases (e.g. GeyserConnect),
    /// make sure the player is logged in before utilizing this field.
    pub bedrock_id: i32,
    /// Whether this dimension behaves like the Nether
    pub is_nether_like: bool,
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

        // Load world coordinate scale for the world border
        let world_coordinate_scale = compound
            .get("coordinate_scale")
            .and_then(|v| match v {
                Value::Double(d) => Some(*d),
                Value::Float(f) => Some(*f as f64),
                Value::Int(i) => Some(*i as f64),
                Value::Long(l) => Some(*l as f64),
                _ => None,
            })
            .unwrap_or(1.0);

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
            // Effects should give us a clue on how this (custom) dimension is supposed to look like
            let effects = compound
                .get("effects")
                .and_then(|v| v.as_string())
                .map(|s| s.as_str())
                .unwrap_or("minecraft:overworld");
            bedrock_id = java_to_bedrock(effects);
            is_nether_like = effects == NETHER_IDENTIFIER;
        }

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
            world_coordinate_scale,
            bedrock_id,
            is_nether_like,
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
