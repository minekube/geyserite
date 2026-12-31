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
    use bedrock_protocol_rs::packet::BlockEntityDataPacket;
    use bedrock_protocol_rs::types::Vector3i;

    if !session.shows_height(position.1) {
        return;
    }
    // Serialize the NBT value to network bytes
    let nbt_bytes = match nbtx::to_net_bytes(block_entity) {
        Ok(bytes) => bytes,
        Err(e) => {
            tracing::warn!("Failed to serialize block entity NBT: {}", e);
            return;
        }
    };

    let packet = BlockEntityDataPacket::with_data(Vector3i::new(position.0, position.1, position.2), nbt_bytes);
    session.send_packet(&packet);

    tracing::trace!("Sent block entity data at ({}, {}, {})", position.0, position.1, position.2);
}
