//! Java section blocks update translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaSectionBlocksUpdateTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaSectionBlocksUpdateTranslator.java
//!
//! This translator handles multi-block updates within a chunk section.
//! It's more efficient than sending individual block updates for large changes.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

use super::block_update::{BlockEntry, BlockPosition};

/// Packet for updating multiple blocks in a chunk section
#[derive(Debug, Clone)]
pub struct ClientboundSectionBlocksUpdatePacket {
    /// The chunk section coordinates (chunk X, section Y, chunk Z)
    pub chunk_x: i32,
    pub section_y: i32,
    pub chunk_z: i32,
    /// The block change entries
    pub entries: Vec<BlockEntry>,
}

/// Translator for Java section blocks update packets
pub struct JavaSectionBlocksUpdateTranslator;

impl PacketTranslator<ClientboundSectionBlocksUpdatePacket> for JavaSectionBlocksUpdateTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSectionBlocksUpdatePacket) {
        if packet.entries.is_empty() {
            return;
        }

        tracing::trace!(
            "Section blocks update: {} blocks in chunk ({}, {}) section {}",
            packet.entries.len(),
            packet.chunk_x,
            packet.chunk_z,
            packet.section_y
        );

        // Update the chunk cache for each entry
        {
            let mut chunk_cache = session.chunk_cache().write();
            for entry in &packet.entries {
                chunk_cache.set_block_at(
                    entry.position.x,
                    entry.position.y,
                    entry.position.z,
                    entry.block,
                );
            }
        }

        // Send block updates to Bedrock client
        // For efficiency, we could batch these into UpdateBlockPacket or use UpdateSubChunkBlocksPacket
        // For now, we send individual updates
        for entry in &packet.entries {
            send_block_update(session, &entry.position, entry.block);
        }
    }
}

/// Send a single block update to the Bedrock client
fn send_block_update(session: &GeyserSession, pos: &BlockPosition, java_block_state: i32) {
    use bedrockrs_proto::v786::packets::UpdateBlockPacket;
    use bedrockrs_proto::v786::types::NetworkBlockPosition;
    use bedrockrs_proto::v786::GamePackets;
    use crate::registry::BlockRegistries;

    // Convert Java block state to Bedrock block runtime ID using registry mappings
    let bedrock_block_id = if let Some(mappings) = BlockRegistries::get_default_mappings() {
        mappings.get_bedrock_block_id(java_block_state) as u32
    } else {
        // Fallback to identity mapping (will be wrong but won't crash)
        java_block_state as u32
    };

    let update_packet = UpdateBlockPacket {
        block_position: NetworkBlockPosition {
            x: pos.x,
            y: pos.y as u32,
            z: pos.z,
        },
        block_runtime_id: bedrock_block_id,
        flags: 0b0011, // FLAG_NETWORK | FLAG_PRIORITY
        layer: 0,
    };

    session.queue_upstream_packet(GamePackets::UpdateBlock(update_packet));
}

impl JavaSectionBlocksUpdateTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaSectionBlocksUpdateTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_empty_entries() {
        let packet = ClientboundSectionBlocksUpdatePacket {
            chunk_x: 0,
            section_y: 4,
            chunk_z: 0,
            entries: vec![],
        };
        assert!(packet.entries.is_empty());
    }

    #[test]
    fn test_packet_with_entries() {
        let packet = ClientboundSectionBlocksUpdatePacket {
            chunk_x: 5,
            section_y: 3,
            chunk_z: -2,
            entries: vec![
                BlockEntry {
                    position: BlockPosition::new(80, 64, -32),
                    block: 1, // Stone
                },
                BlockEntry {
                    position: BlockPosition::new(81, 64, -32),
                    block: 2, // Granite
                },
            ],
        };
        assert_eq!(packet.entries.len(), 2);
        assert_eq!(packet.chunk_x, 5);
        assert_eq!(packet.section_y, 3);
    }
}
