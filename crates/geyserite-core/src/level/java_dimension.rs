//! Java Edition dimension information
//!
//! Ported from: org/geysermc/geyser/level/JavaDimension.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/JavaDimension.java

use std::ops::RangeInclusive;

use geyserite_api::util::Identifier;

use crate::level::bedrock_dimension::NETHER_IDENTIFIER;
use crate::session::cache::registry::RegistryEntryContext;
use crate::util::java_to_bedrock;
use crate::util::nbt_map::{as_compound, NbtMapExt};

/// The information we store from the current Java dimension
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JavaDimension {
    pub min_y: i32,
    pub height: i32,
    /// Whether piglins and hoglins are safe from conversion in this dimension.
    /// This controls if they have the shaking effect applied in the dimension.
    pub piglin_safe: bool,
    /// Used when calculating movement in lava for client-side vehicles
    pub ultrawarm: bool,
    /// The Bedrock dimension this one is shown as
    pub bedrock_id: i32,
    pub is_nether_like: bool,
    /// The clock that is shown in this dimension
    pub default_clock: Option<String>,
}

/// The limits of vanilla (`DimensionType.MIN_Y`, `MAX_Y` and `Y_SIZE`). Java Geyser takes any height,
/// and loses only the packet when its heap is full. Here the memory for the sections of a chunk
/// would end the process, and a negative height would be a huge number of sections.
const MIN_Y: RangeInclusive<i32> = -2032..=2031;
/// Vanilla wants 16 blocks at least. Without a height, a dimension is empty here and in Java.
const HEIGHT: RangeInclusive<i32> = 0..=4064;

impl JavaDimension {
    /// Fails if the heights don't consist of whole sections, or are none that vanilla allows
    pub fn read(entry: &RegistryEntryContext) -> Result<Self, String> {
        let empty = Default::default();
        let dimension = as_compound(entry.data()).unwrap_or(&empty);
        // Logical height can be ignored probably - seems to be for artificial limits like the Nether
        let min_y = dimension.int("min_y");
        let height = dimension.int("height");
        if min_y % 16 != 0 {
            return Err(format!("Minimum Y must be a multiple of 16: {min_y}"));
        }
        if height % 16 != 0 {
            return Err(format!("Height must be a multiple of 16: {height}"));
        }
        if !MIN_Y.contains(&min_y) || !HEIGHT.contains(&height) {
            return Err(format!("A dimension can't start at {min_y} and be {height} blocks high"));
        }

        // How a custom dimension is supposed to look like
        let skybox = match dimension.string("skybox") {
            "none" => NETHER_IDENTIFIER,
            "end" => "minecraft:the_end",
            _ => "minecraft:overworld",
        };
        // Based off the ID - THE ID CAN CHANGE!!! https://github.com/GeyserMC/Geyser/issues/4837
        let id = entry.id();
        let resembles = if id.starts_with("minecraft:") { id } else { skybox };

        // The dimension a custom dimension resembles is also the one whose clock it should follow.
        // Note that custom dimension types can also live in the minecraft namespace.
        let default_clock = dimension
            .get("default_clock")
            .and_then(|clock| clock.as_string())
            .and_then(|clock| Identifier::parse(clock).ok())
            .map(|clock| clock.to_string())
            .or_else(|| common_clock(resembles))
            .or_else(|| common_clock(skybox));

        Ok(Self {
            min_y,
            height,
            piglin_safe: dimension.byte("piglin_safe") != 0,
            ultrawarm: dimension.byte("ultrawarm") != 0,
            bedrock_id: java_to_bedrock(resembles),
            is_nether_like: resembles == NETHER_IDENTIFIER,
            default_clock,
        })
    }
}

/// The nether has no clock
fn common_clock(dimension: &str) -> Option<String> {
    matches!(dimension, "minecraft:overworld" | "minecraft:the_end").then(|| dimension.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::bedrock_dimension::{DEFAULT_NETHER_ID, END_ID, OVERWORLD_ID};
    use geyserite_protocol_java::packets::clientbound::RegistryEntry;
    use nbtx::Value;
    use std::collections::HashMap;

    fn read(id: &str, data: &[(&str, Value)]) -> Result<JavaDimension, String> {
        let data = data.iter().map(|(key, value)| (key.to_string(), value.clone())).collect();
        let entry = RegistryEntry { id: id.to_string(), data: Some(Value::Compound(data)) };
        JavaDimension::read(&RegistryEntryContext::new(&entry, &HashMap::new(), None))
    }

    fn text(value: &str) -> Value {
        Value::String(value.to_string())
    }

    #[test]
    fn a_vanilla_dimension_is_known_by_its_id() {
        let nether = read(
            "minecraft:the_nether",
            &[
                ("min_y", Value::Int(0)),
                ("height", Value::Int(256)),
                ("piglin_safe", Value::Byte(1)),
                ("ultrawarm", Value::Byte(1)),
                ("skybox", text("none")),
            ],
        );
        let expected = JavaDimension {
            min_y: 0,
            height: 256,
            piglin_safe: true,
            ultrawarm: true,
            bedrock_id: DEFAULT_NETHER_ID,
            is_nether_like: true,
            default_clock: None,
        };
        assert_eq!(nether, Ok(expected));
    }

    #[test]
    fn a_custom_dimension_looks_like_its_skybox() {
        for (skybox, bedrock_id, clock) in [
            ("none", DEFAULT_NETHER_ID, None),
            ("end", END_ID, Some("minecraft:the_end")),
            ("overworld", OVERWORLD_ID, Some("minecraft:overworld")),
            ("", OVERWORLD_ID, Some("minecraft:overworld")),
        ] {
            let dimension = read("custom:dimension", &[("skybox", text(skybox))]).unwrap();
            assert_eq!(dimension.bedrock_id, bedrock_id, "{skybox}");
            assert_eq!(dimension.is_nether_like, bedrock_id == DEFAULT_NETHER_ID, "{skybox}");
            assert_eq!(dimension.default_clock.as_deref(), clock, "{skybox}");
        }
    }

    #[test]
    fn the_declared_clock_wins_if_it_is_valid() {
        let clock = |id, clock| {
            read(id, &[("default_clock", text(clock)), ("skybox", text("end"))])
                .unwrap()
                .default_clock
        };
        assert_eq!(clock("minecraft:overworld", "custom:clock").as_deref(), Some("custom:clock"));
        let overworld = clock("minecraft:overworld", "Not Valid!");
        assert_eq!(overworld.as_deref(), Some("minecraft:overworld"));
        // A custom dimension in the namespace of Minecraft
        let custom = clock("minecraft:overworld_caves", "Not Valid!");
        assert_eq!(custom.as_deref(), Some("minecraft:the_end"));
    }

    #[test]
    fn heights_consist_of_whole_sections() {
        assert!(read("minecraft:overworld", &[("min_y", Value::Int(-63))]).is_err());
        assert!(read("minecraft:overworld", &[("height", Value::Int(100))]).is_err());
    }

    #[test]
    fn only_heights_of_vanilla_are_taken() {
        for (min_y, height, taken) in [
            (-2032, 4064, true),
            (2016, 16, true),
            (0, i32::MAX & !15, false),
            (0, 4080, false),
            (0, -16, false),
            (i32::MIN, 256, false),
            (-2048, 256, false),
            (2032, 16, false),
        ] {
            let heights = [("min_y", Value::Int(min_y)), ("height", Value::Int(height))];
            assert_eq!(read("custom:dimension", &heights).is_ok(), taken, "{min_y} {height}");
        }
    }
}
