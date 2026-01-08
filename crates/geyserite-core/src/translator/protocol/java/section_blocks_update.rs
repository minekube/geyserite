//! Java section blocks update translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaSectionBlocksUpdateTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaSectionBlocksUpdateTranslator.java
//!
//! This translator handles multi-block updates within a chunk section.
//! Like the Java implementation, it calls the same block update logic for each entry.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

use super::block_update::{BlockPosition, update_block};

// Re-export protocol types for use by java_handler
pub use geyserite_protocol_java::packets::ClientboundSectionBlocksUpdatePacket;

/// Translator for Java section blocks update packets
pub struct JavaSectionBlocksUpdateTranslator;

impl PacketTranslator<ClientboundSectionBlocksUpdatePacket> for JavaSectionBlocksUpdateTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSectionBlocksUpdatePacket) {
        if packet.entries.is_empty() {
            return;
        }

        tracing::trace!(
            "Section blocks update: {} blocks in section ({}, {}, {})",
            packet.entries.len(),
            packet.section_x,
            packet.section_y,
            packet.section_z
        );

        // Process each block update using the same logic as single block updates
        // This matches Java Geyser which calls updateServerCorrectBlockState for each entry
        for entry in &packet.entries {
            let pos = BlockPosition::new(entry.position.x, entry.position.y, entry.position.z);
            update_block(session, &pos, entry.block);
        }
    }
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
    use geyserite_protocol_java::packets::{BlockChangeEntry, BlockPos};

    #[test]
    fn test_empty_entries() {
        let packet = ClientboundSectionBlocksUpdatePacket {
            section_x: 0,
            section_y: 4,
            section_z: 0,
            entries: vec![],
        };
        assert!(packet.entries.is_empty());
    }

    #[test]
    fn test_packet_with_entries() {
        let packet = ClientboundSectionBlocksUpdatePacket {
            section_x: 5,
            section_y: 3,
            section_z: -2,
            entries: vec![
                BlockChangeEntry {
                    position: BlockPos::new(80, 64, -32),
                    block: 1, // Stone
                },
                BlockChangeEntry {
                    position: BlockPos::new(81, 64, -32),
                    block: 2, // Granite
                },
            ],
        };
        assert_eq!(packet.entries.len(), 2);
        assert_eq!(packet.section_x, 5);
        assert_eq!(packet.section_y, 3);
    }
}
