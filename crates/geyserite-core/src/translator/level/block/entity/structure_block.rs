//! Structure block entity translator
//!
//! Ported from: org/geysermc/geyser/translator/level/block/entity/StructureBlockBlockEntityTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/level/block/entity/StructureBlockBlockEntityTranslator.java
//!
//! Translates structure block entity data from Java to Bedrock format.

use super::{BlockEntityNbtBuilder, BlockEntityTranslator};

/// Structure mirror types
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum StructureMirror {
    None = 0,
    X = 1,
    Z = 2,
    Xz = 3,
}

/// Structure rotation types
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum StructureRotation {
    None = 0,
    Rotate90 = 1,
    Rotate180 = 2,
    Rotate270 = 3,
}

/// Translator for structure block entities
pub struct StructureBlockBlockEntityTranslator;

impl BlockEntityTranslator for StructureBlockBlockEntityTranslator {
    fn translate_tag(
        &self,
        java_nbt: Option<&nbtx::Value>,
        _block_state: i32,
        builder: &mut BlockEntityNbtBuilder,
    ) {
        let java_nbt = match java_nbt {
            Some(nbt) => nbt,
            None => return,
        };

        if let nbtx::Value::Compound(compound) = java_nbt {
            if compound.len() < 5 {
                return; // Not enough data
            }

            // Structure name
            if let Some(nbtx::Value::String(name)) = compound.get("name") {
                builder.put_string("structureName", name.clone());
            }

            // Mode: SAVE=1, LOAD=2, CORNER=3, DATA=4
            let mode = compound.get("mode").and_then(|v| {
                if let nbtx::Value::String(s) = v { Some(s.as_str()) } else { None }
            }).unwrap_or("SAVE");

            let bedrock_mode = match mode {
                "LOAD" => 2,
                "CORNER" => 3,
                "DATA" => 4,
                _ => 1, // SAVE
            };
            builder.put_int("data", bedrock_mode);
            builder.put_string("dataField", "".to_string());

            // Mirror: NONE, FRONT_BACK (X), LEFT_RIGHT (Z)
            let mirror = compound.get("mirror").and_then(|v| {
                if let nbtx::Value::String(s) = v { Some(s.as_str()) } else { None }
            }).unwrap_or("NONE");

            let bedrock_mirror = match mirror {
                "FRONT_BACK" => StructureMirror::X,
                "LEFT_RIGHT" => StructureMirror::Z,
                _ => StructureMirror::None,
            };
            builder.put_byte("mirror", bedrock_mirror as i8);

            // Rotation: NONE, CLOCKWISE_90, CLOCKWISE_180, COUNTERCLOCKWISE_90
            let rotation = compound.get("rotation").and_then(|v| {
                if let nbtx::Value::String(s) = v { Some(s.as_str()) } else { None }
            }).unwrap_or("NONE");

            let bedrock_rotation = match rotation {
                "CLOCKWISE_90" => StructureRotation::Rotate90,
                "CLOCKWISE_180" => StructureRotation::Rotate180,
                "COUNTERCLOCKWISE_90" => StructureRotation::Rotate270,
                _ => StructureRotation::None,
            };
            builder.put_byte("rotation", bedrock_rotation as i8);

            // Boolean/byte values
            copy_byte_if_exists(compound, builder, "ignoreEntities");

            if let Some(nbtx::Value::Byte(v)) = compound.get("powered") {
                builder.put_byte("isPowered", *v);
            }

            if let Some(nbtx::Value::Long(v)) = compound.get("seed") {
                builder.put_long("seed", *v);
            }

            if let Some(nbtx::Value::Byte(v)) = compound.get("showboundingbox") {
                builder.put_byte("showBoundingBox", *v);
            }

            // Size
            let size_x = get_int(compound, "sizeX").unwrap_or(0);
            let size_y = get_int(compound, "sizeY").unwrap_or(0);
            let size_z = get_int(compound, "sizeZ").unwrap_or(0);

            builder.put_int("xStructureSize", size_x);
            builder.put_int("yStructureSize", size_y);
            builder.put_int("zStructureSize", size_z);

            // Position/offset - needs adjustment for mirror/rotation
            let pos_x = get_int(compound, "posX").unwrap_or(0);
            let pos_y = get_int(compound, "posY").unwrap_or(0);
            let pos_z = get_int(compound, "posZ").unwrap_or(0);

            let (offset_x, offset_z) = calculate_offset(bedrock_rotation, bedrock_mirror, size_x, size_z);

            builder.put_int("xStructureOffset", pos_x + offset_x);
            builder.put_int("yStructureOffset", pos_y);
            builder.put_int("zStructureOffset", pos_z + offset_z);

            // Integrity
            if let Some(nbtx::Value::Float(v)) = compound.get("integrity") {
                builder.put_float("integrity", *v);
            }
        }
    }
}

fn copy_byte_if_exists(
    compound: &std::collections::HashMap<String, nbtx::Value>,
    builder: &mut BlockEntityNbtBuilder,
    name: &str,
) {
    if let Some(nbtx::Value::Byte(v)) = compound.get(name) {
        builder.put_byte(name, *v);
    }
}

fn get_int(compound: &std::collections::HashMap<String, nbtx::Value>, name: &str) -> Option<i32> {
    compound.get(name).and_then(|v| {
        if let nbtx::Value::Int(i) = v { Some(*i) } else { None }
    })
}

/// Calculate offset adjustment for mirror/rotation
fn calculate_offset(rotation: StructureRotation, mirror: StructureMirror, size_x: i32, size_z: i32) -> (i32, i32) {
    // Mirror and rotation affect how offsets are calculated
    // This is a simplified implementation - full version would match Java's StructureBlockUtils
    let mut offset_x = 0;
    let mut offset_z = 0;

    match mirror {
        StructureMirror::X => offset_z = -(size_z - 1),
        StructureMirror::Z => offset_x = -(size_x - 1),
        _ => {}
    }

    match rotation {
        StructureRotation::Rotate90 => {
            let tmp = offset_x;
            offset_x = -offset_z;
            offset_z = tmp;
        }
        StructureRotation::Rotate180 => {
            offset_x = -offset_x - (size_x - 1);
            offset_z = -offset_z - (size_z - 1);
        }
        StructureRotation::Rotate270 => {
            let tmp = offset_x;
            offset_x = offset_z;
            offset_z = -tmp - (size_x - 1);
        }
        _ => {}
    }

    (offset_x, offset_z)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::translator::level::block::entity::BlockEntityType;
    use std::collections::HashMap;

    #[test]
    fn test_translate_structure_block() {
        let translator = StructureBlockBlockEntityTranslator;
        let mut builder = BlockEntityNbtBuilder::new(BlockEntityType::StructureBlock, 0, 64, 0);

        let mut compound = HashMap::new();
        compound.insert("name".to_string(), nbtx::Value::String("test_structure".to_string()));
        compound.insert("mode".to_string(), nbtx::Value::String("SAVE".to_string()));
        compound.insert("mirror".to_string(), nbtx::Value::String("NONE".to_string()));
        compound.insert("rotation".to_string(), nbtx::Value::String("NONE".to_string()));
        compound.insert("sizeX".to_string(), nbtx::Value::Int(10));
        compound.insert("sizeY".to_string(), nbtx::Value::Int(5));
        compound.insert("sizeZ".to_string(), nbtx::Value::Int(10));
        compound.insert("posX".to_string(), nbtx::Value::Int(0));
        compound.insert("posY".to_string(), nbtx::Value::Int(0));
        compound.insert("posZ".to_string(), nbtx::Value::Int(0));

        let java_nbt = nbtx::Value::Compound(compound);
        translator.translate_tag(Some(&java_nbt), 0, &mut builder);

        assert!(builder.fields.iter().any(|(k, _)| k == "structureName"));
        assert!(builder.fields.iter().any(|(k, _)| k == "data"));
        assert!(builder.fields.iter().any(|(k, _)| k == "xStructureSize"));
    }
}
