//! Java section blocks update translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaSectionBlocksUpdateTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaSectionBlocksUpdateTranslator.java
//!
//! Handles multi-block updates within a chunk section. This ports
//! GeyserMC/Geyser@9f6db69c9 ("More efficient multi block updates", #6307),
//! plus its two immediate same-week follow-up fixes GeyserMC/Geyser@4adfe0be3
//! (#6331, the packet's `position` field must be set or the Bedrock codec's
//! `writeBlockPosition` throws on a null Vector3i) and GeyserMC/Geyser@09a4af4cf
//! (#6333, the "skip unchanged blocks" optimization is only valid when a
//! chunk-cache palette is actually available to compare against). All three
//! are ported together since 9f6db69c9 alone is not safely shippable - it
//! would panic in the Java reference implementation, and the intermediate
//! state was never a real release.
//!
//! Unlike upstream Java Geyser, this port only targets Standalone mode, whose
//! `WorldManager.hasOwnChunkCache()` always returns `false` (see
//! `GeyserWorldManager.hasOwnChunkCache()` in Java), meaning `ChunkCache` is
//! unconditionally the source of truth here. But chunks that nobody reads can
//! be on the disk. Then the old block is unknown, which is the same as the
//! `palette == null` branch in Java: nothing is skipped, and the water is
//! always sent.
//!
//! Batches all block changes in one section update into a single
//! `UpdateSubChunkBlocksPacket` instead of one `UpdateBlockPacket` per block,
//! matching Java's palette-diffing, item-frame-refresh, and waterlogging
//! (layer 1) handling. See the module-level doc comment on
//! `bedrock_protocol_rs::packet::UpdateSubChunkBlocksPacket` for the wire
//! format.
//!
//! Blocks of a special type don't go into the packet with all changes. They are sent on their own
//! by [`send_block`], which may need the chunk cache. That's why it happens after this translator
//! is done with it.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use crate::util::repeats::keep_last_entries;

use crate::level::block::{is_waterlogged, BlockState};
use crate::level::block::update::{is_special, refresh_item_frame, send_block};
use crate::session::cache::block_break::BlockPos as BreakBlockPos;
use crate::session::cache::OldBlock;

// Re-export protocol types for use by java_handler
pub use geyserite_protocol_java::packets::ClientboundSectionBlocksUpdatePacket;

/// `UpdateBlockFlag::Neighbors.bit() | UpdateBlockFlag::Network.bit()`.
/// Precomputed since `UpdateBlockFlag::bit()` isn't `const fn`; mirrors
/// Java's `private static final int FLAG_ALL = 1 << Flag.NEIGHBORS.ordinal() | 1 << Flag.NETWORK.ordinal();`
const FLAG_ALL: u32 = 0b11;

/// Java's AIR block state ID (always 0).
const AIR_BLOCK_STATE: i32 = 0;

/// Translator for Java section blocks update packets
pub struct JavaSectionBlocksUpdateTranslator;

impl PacketTranslator<ClientboundSectionBlocksUpdatePacket> for JavaSectionBlocksUpdateTranslator {
    fn translate(&self, session: &GeyserSession, mut packet: ClientboundSectionBlocksUpdatePacket) {
        if packet.entries.is_empty() {
            return;
        }
        keep_last_entries(&mut packet.entries, 16 * 16 * 16, |entry| {
            (entry.position.x, entry.position.y, entry.position.z)
        });

        tracing::trace!(
            "Section blocks update: {} blocks in section ({}, {}, {})",
            packet.entries.len(),
            packet.section_x,
            packet.section_y,
            packet.section_z
        );

        let mut chunk_cache = session.chunk_cache().write();
        // Section isn't loaded (or out of the world's height range) - nothing to update.
        if !chunk_cache.has_section(packet.section_x, packet.section_y, packet.section_z) {
            return;
        }

        // Fetched once for the whole packet rather than per-entry.
        let mappings = session.block_mappings();

        // Matches Java's `Vector3i clientBreakPos = session.getBlockBreakHandler().getCurrentBlockPos();`,
        // computed once before the loop.
        let client_break_pos: Option<BreakBlockPos> = session.block_break_handler().current_block_pos();

        let mut special_blocks = Vec::new();
        let mut standard_blocks = Vec::new();
        let mut extra_blocks = Vec::new();

        use bedrock_protocol_rs::packet::SubChunkBlockChangeEntry;

        for entry in &packet.entries {
            let pos = entry.position;
            let pos_tuple: BreakBlockPos = (pos.x, pos.y, pos.z);

            // Both also for the unchanged blocks that are skipped below
            session.world_cache().remove_prediction(pos_tuple);
            if client_break_pos == Some(pos_tuple) {
                session
                    .block_break_handler()
                    .set_updated_server_block_state_id(Some(entry.block));
            }

            let Some(old_block) = chunk_cache.replace_block(pos.x, pos.y, pos.z, entry.block) else { continue };
            if old_block == OldBlock::Known(entry.block) {
                // Skip unchanged blocks which may occur with older versions of Minecraft
                continue;
            }

            // Item frames are blocks in Bedrock. If there is still one, air must not replace it.
            if entry.block == AIR_BLOCK_STATE && refresh_item_frame(session, pos_tuple) {
                continue;
            }

            let state = BlockState::from_java_id(entry.block);
            if is_special(state) {
                special_blocks.push((state, pos_tuple));
                continue;
            }

            // Skull is gone
            session.skull_cache().write().remove_skull(session, pos_tuple);

            let bedrock_runtime_id = mappings
                .as_ref()
                .map(|m| m.get_bedrock_block_id(entry.block) as u32)
                .unwrap_or(0);

            standard_blocks.push(SubChunkBlockChangeEntry::new(
                pos.x,
                pos.y,
                pos.z,
                bedrock_runtime_id,
                FLAG_ALL,
            ));

            let waterlogged = is_waterlogged(entry.block);
            let has_changed = match old_block {
                OldBlock::Known(old_block) => is_waterlogged(old_block) != waterlogged,
                // As in Java if there is no chunk to look at
                OldBlock::Unknown => true,
            };
            if has_changed {
                let layer_runtime_id = if waterlogged {
                    mappings.as_ref().map(|m| m.bedrock_water_id as u32).unwrap_or(0)
                } else {
                    mappings
                        .as_ref()
                        .map(|m| m.bedrock_air.runtime_id as u32)
                        .unwrap_or(0)
                };
                extra_blocks.push(SubChunkBlockChangeEntry::new(
                    pos.x,
                    pos.y,
                    pos.z,
                    layer_runtime_id,
                    0,
                ));
            }
        }

        chunk_cache.pack_changes(packet.section_x, packet.section_z);
        drop(chunk_cache);

        for (state, position) in special_blocks {
            send_block(session, state, position);
        }

        if standard_blocks.is_empty() {
            return;
        }

        use bedrock_protocol_rs::packet::UpdateSubChunkBlocksPacket;
        let update_packet = UpdateSubChunkBlocksPacket {
            position_x: packet.section_x << 4,
            position_y: packet.section_y << 4,
            position_z: packet.section_z << 4,
            standard_blocks,
            extra_blocks,
        };
        session.send_packet(&update_packet);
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
    use bedrock_protocol_rs::packet::UpdateSubChunkBlocksPacket;
    use geyserite_protocol_java::data::DataPalette;
    use geyserite_protocol_java::packets::{BlockChangeEntry, BlockPos, ClientboundBlockUpdatePacket};

    use crate::level::block::java_block::state;
    use crate::level::chunk::PackedChunk;
    use crate::translator::protocol::bedrock::player_auth_input::tests::standing_player;
    use crate::translator::protocol::java::JavaBlockUpdateTranslator;

    #[tokio::test]
    async fn updates_do_not_wait_for_a_chunk_on_the_disk() {
        let session = GeyserSession::for_test().await;
        let id = |name: &str| state(name, &[]).java_id();
        let (stone, dirt) = (id("minecraft:stone"), id("minecraft:dirt"));
        {
            let mut section = DataPalette::create_for_block_state(stone, 30_000);
            // No other test has this chunk
            section.set(7, 7, 7, id("minecraft:raw_gold_block"));
            section.set(3, 9, 7, id("minecraft:raw_iron_block"));
            let mut chunks = session.chunk_cache().write();
            chunks.add_to_cache(0, 0, PackedChunk::new(&vec![section; 24]));
            chunks.move_to_file();
        }
        let update = |blocks: &[(i32, i32)]| {
            let entries = blocks.iter().map(|(x, block)| BlockChangeEntry { position: BlockPos::new(*x, 64, 0), block: *block });
            let entries = entries.collect();
            JavaSectionBlocksUpdateTranslator
                .translate(&session, ClientboundSectionBlocksUpdatePacket { section_x: 0, section_y: 4, section_z: 0, entries });
            let sent = session.take_sent::<UpdateSubChunkBlocksPacket>();
            sent.first().map(|packet| (packet.standard_blocks.len(), packet.extra_blocks.len()))
        };
        // Both could be new, and there could have been water
        assert_eq!(update(&[(1, stone), (2, dirt)]), Some((2, 2)));
        // Now they are known
        assert_eq!(update(&[(1, stone), (2, dirt)]), None);
        assert_eq!(update(&[(1, dirt), (2, stone)]), Some((2, 0)));

        let entry = BlockChangeEntry { position: BlockPos::new(3, 64, 0), block: dirt };
        JavaBlockUpdateTranslator.translate(&session, ClientboundBlockUpdatePacket { entry });
        let chunks = session.chunk_cache().read();
        assert_eq!([1, 2, 3].map(|x| chunks.get_block_at(x, 64, 0)), [dirt, stone, dirt]);
        assert!(!chunks.is_in_memory(0, 0));
        assert_eq!(chunks.get_block_at(4, 64, 0), stone);
        assert!(chunks.is_in_memory(0, 0));
    }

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

    #[tokio::test]
    async fn a_block_that_changes_very_often_is_sent_once() {
        let session = standing_player().await;
        session.sent_packets.lock().clear();
        let position = BlockPos::new(3, 70, 3);
        let entries = (0..10_001).map(|index| BlockChangeEntry { position, block: 1 + index % 2 }).collect();
        let packet = ClientboundSectionBlocksUpdatePacket { section_x: 0, section_y: 4, section_z: 0, entries };
        JavaSectionBlocksUpdateTranslator.translate(&session, packet);
        assert_eq!(session.get_block_at(3, 70, 3), 1);
        assert!(session.sent_packets.lock().iter().map(|packet| packet.len()).sum::<usize>() < 100);
    }

    #[test]
    fn test_flag_all_matches_update_block_flag_bits() {
        use bedrock_protocol_rs::packet::UpdateBlockFlag;
        assert_eq!(
            FLAG_ALL,
            UpdateBlockFlag::Neighbors.bit() | UpdateBlockFlag::Network.bit()
        );
    }
}
