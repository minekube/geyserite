//! Block entity utility functions
//!
//! Ported from: org/geysermc/geyser/util/BlockEntityUtils.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/BlockEntityUtils.java
//!
//! Utilities for sending block entity updates to the Bedrock client.

use crate::session::GeyserSession;

/// Send a block entity data update to the Bedrock client
///
/// This sends a BlockEntityDataPacket with the given NBT data at the specified position.
pub fn update_block_entity(session: &GeyserSession, block_entity: &nbtx::Value, position: (i32, i32, i32)) {
    use bedrock_protocol_rs::packet::{BlockEntityDataPacket, BlockPosition};

    // Serialize the NBT value to network bytes
    let nbt_bytes = match nbtx::to_net_bytes(block_entity) {
        Ok(bytes) => bytes,
        Err(e) => {
            tracing::warn!("Failed to serialize block entity NBT: {}", e);
            return;
        }
    };

    let packet = BlockEntityDataPacket::with_data(
        BlockPosition::new(position.0, position.1 as u32, position.2),
        nbt_bytes,
    );
    session.send_packet(&packet);

    tracing::trace!(
        "Sent block entity data at ({}, {}, {})",
        position.0,
        position.1,
        position.2
    );
}

/// Get the Bedrock block entity ID from a Java block entity type
///
/// Most IDs are just PascalCase versions of the Java ID, but some have
/// special translations.
pub fn get_bedrock_block_entity_id(java_type: &str) -> String {
    // Special translations
    match java_type {
        "enchanting_table" => return "EnchantTable".to_string(),
        "jigsaw" => return "JigsawBlock".to_string(),
        "piston" => return "PistonArm".to_string(),
        "trapped_chest" => return "Chest".to_string(),
        _ => {}
    }

    // Convert snake_case to PascalCase
    java_type
        .split('_')
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                None => String::new(),
                Some(first) => {
                    first.to_uppercase().collect::<String>() + chars.as_str().to_lowercase().as_str()
                }
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_block_entity_id_conversion() {
        assert_eq!(get_bedrock_block_entity_id("chest"), "Chest");
        assert_eq!(get_bedrock_block_entity_id("furnace"), "Furnace");
        assert_eq!(get_bedrock_block_entity_id("brewing_stand"), "BrewingStand");
        assert_eq!(get_bedrock_block_entity_id("enchanting_table"), "EnchantTable");
        assert_eq!(get_bedrock_block_entity_id("piston"), "PistonArm");
    }
}
