//! Mappings reader trait
//!
//! Ported from: org/geysermc/geyser/registry/mappings/versions/MappingsReader.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/mappings/versions/MappingsReader.java

use geyserite_api::item::custom::{CustomItemData, CustomRenderOffsets, Hand, Offset, OffsetXYZ};
use crate::registry::mappings::CustomBlockMapping;
use crate::item::InvalidCustomMappingsFileException;
use serde_json::Value as JsonValue;
use std::path::Path;

/// Abstract reader for custom mappings files
///
/// Implementations handle different versions of the mappings file format
pub trait MappingsReader {
    /// Read all item mappings from a file and invoke the consumer for each entry
    fn read_item_mappings<F>(&self, file: &Path, mappings_root: &JsonValue, consumer: F)
    where
        F: FnMut(&str, Box<dyn CustomItemData>);

    /// Read all block mappings from a file and invoke the consumer for each entry
    fn read_block_mappings<F>(&self, file: &Path, mappings_root: &JsonValue, consumer: F)
    where
        F: FnMut(&str, CustomBlockMapping);

    /// Parse a single item mapping entry from JSON
    fn read_item_mapping_entry(&self, node: &JsonValue) -> Result<Box<dyn CustomItemData>, InvalidCustomMappingsFileException>;

    /// Parse a single block mapping entry from JSON
    fn read_block_mapping_entry(&self, identifier: &str, node: &JsonValue) -> Result<CustomBlockMapping, InvalidCustomMappingsFileException>;

    /// Parse custom render offsets from JSON
    fn from_json_object(&self, node: Option<&JsonValue>) -> Option<CustomRenderOffsets> {
        let node = node?;
        if !node.is_object() {
            return None;
        }

        Some(CustomRenderOffsets {
            main_hand: self.get_hand_offsets(node, "main_hand"),
            offhand: self.get_hand_offsets(node, "off_hand"),
        })
    }

    /// Parse hand-specific offsets from JSON
    fn get_hand_offsets(&self, node: &JsonValue, hand: &str) -> Option<Hand> {
        let hand_node = node.get(hand)?;
        if !hand_node.is_object() {
            return None;
        }

        Some(Hand {
            first_person: self.get_perspective_offsets(hand_node, "first_person"),
            third_person: self.get_perspective_offsets(hand_node, "third_person"),
        })
    }

    /// Parse perspective-specific offsets from JSON
    fn get_perspective_offsets(&self, node: &JsonValue, perspective: &str) -> Option<Offset> {
        let perspective_node = node.get(perspective)?;
        if !perspective_node.is_object() {
            return None;
        }

        Some(Offset {
            position: self.get_offset_xyz(perspective_node, "position"),
            rotation: self.get_offset_xyz(perspective_node, "rotation"),
            scale: self.get_offset_xyz(perspective_node, "scale"),
        })
    }

    /// Parse XYZ offset coordinates from JSON
    fn get_offset_xyz(&self, node: &JsonValue, offset_type: &str) -> Option<OffsetXYZ> {
        let offset_node = node.get(offset_type)?;
        if !offset_node.is_object() {
            return None;
        }

        let x = offset_node.get("x")?.as_f64()? as f32;
        let y = offset_node.get("y")?.as_f64()? as f32;
        let z = offset_node.get("z")?.as_f64()? as f32;

        Some(OffsetXYZ { x, y, z })
    }
}
