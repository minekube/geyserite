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
//! unconditionally the source of truth here - there is no "cache disabled"
//! branch to port (Java's `session.getChunkCache().isCache()` check and the
//! `palette == null` fallback path it guards are Spigot-only concerns).
//!
//! Batches all block changes in one section update into a single
//! `UpdateSubChunkBlocksPacket` instead of one `UpdateBlockPacket` per block,
//! matching Java's palette-diffing, item-frame-refresh, and waterlogging
//! (layer 1) handling. See the module-level doc comment on
//! `bedrock_protocol_rs::packet::UpdateSubChunkBlocksPacket` for the wire
//! format.
//!
//! ## Per-block-class special handling (beds/shulker boxes/chests/lecterns)
//!
//! Java's translator falls back to `blockState.block().updateBlock(session, blockState, position)`
//! for any Java block state whose backing `Block` is not the generic `Block`
//! class (e.g. pistons mid-extension, trapdoors, walls with skulls, chests, shulker boxes,
//! lecterns) *instead* of emitting a generic `UpdateBlockPacket`/`BlockChangeEntry` for it -
//! and, critically, `continue`s without ever adding that entry to the batch at all. This port's
//! single-block-update path (`crate::translator::protocol::java::block_update::update_block`)
//! ports that dispatch for beds/shulker boxes/chests/lecterns (see its doc comment), but that
//! function itself is *not* reusable here: this translator holds `session.chunk_cache()`'s write
//! lock for its entire loop below to mutate the chunk-section palette directly, and
//! `update_block()` takes that same lock internally, so calling it from inside this loop would
//! self-deadlock. Instead, `is_specially_handled_block_state`/`lectern_update_guard`/
//! `send_update_block_packet`/`send_waterlogged_update`/`resend_bedrock_only_block_entity_tag`
//! (all confirmed not to touch `chunk_cache`) are called directly against the already-held
//! `palette`, matching `update_block()`'s behavior without its locking. Every remaining entry
//! still goes through the generic `standard_blocks` batch path below, matching Java's `else`
//! branch exactly.
//!
//! The "hack to avoid looking up blockstates for the currently broken position each tick"
//! (Java's `BlockBreakHandler#getCurrentBlockPos` / `#setUpdatedServerBlockStateId`) and the
//! unverified-prediction rollback map (`WorldCache#removePrediction`) are ported and wired
//! here, matching Java's `translate()` exactly: `session.getWorldCache().removePrediction()`
//! and the break-position hack both run for every entry, before the "skip unchanged blocks"
//! check. `GeyserSession::block_break_handler()` and `WorldCache`'s prediction map
//! (`WorldCache::update_server_correct_block_state` / `remove_prediction` /
//! `end_predictions_up_to`) are the session-level wiring this depends on - see those for
//! details. `BlockBreakHandler` is fed real Bedrock `PlayerAuthInputPacket` data (see
//! `network::handler::handle_player_auth_input`), so `current_block_pos()` reflects a real
//! in-progress break whenever one exists, matching Java.

use crate::registry::BlockRegistries;
use crate::session::GeyserSession;
use crate::translator::protocol::java::block_update;
use crate::translator::PacketTranslator;

use crate::entity::item_frame::BlockPos as ItemFrameBlockPos;
use crate::session::cache::block_break::BlockPos as BreakBlockPos;
use crate::session::cache::skull_cache::BlockPos as SkullBlockPos;
use crate::session::cache::world_cache::block_break_hack_matches;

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

        let mut chunk_cache = session.chunk_cache().write();
        let palette = match chunk_cache.get_or_create_chunk_section(
            packet.section_x,
            packet.section_y,
            packet.section_z,
        ) {
            Some(p) => p,
            // Section isn't loaded (or out of the world's height range) - nothing to update.
            None => return,
        };

        let waterlogged_states = BlockRegistries::waterlogged_states();
        // Fetched once for the whole packet rather than per-entry.
        let mappings = session.block_mappings();

        // Matches Java's `Vector3i clientBreakPos = session.getBlockBreakHandler().getCurrentBlockPos();`,
        // computed once before the loop.
        let client_break_pos: Option<BreakBlockPos> = session.block_break_handler().current_block_pos();

        let mut standard_blocks = Vec::new();
        let mut extra_blocks = Vec::new();

        use bedrock_protocol_rs::packet::SubChunkBlockChangeEntry;

        for entry in &packet.entries {
            let pos = entry.position;
            let pos_tuple: BreakBlockPos = (pos.x, pos.y, pos.z);

            // Matches Java's `session.getWorldCache().removePrediction(entry.getPosition());`
            // and the immediately following break-position hack - both run for *every* entry,
            // even ones the "skip unchanged blocks" check below will later ignore.
            session.world_cache().remove_prediction(pos_tuple);

            // Hack to avoid looking up blockstates for the currently broken position each tick.
            if block_break_hack_matches(client_break_pos, pos_tuple) {
                session
                    .block_break_handler()
                    .set_updated_server_block_state_id(Some(entry.block));
            }

            let local_x = (pos.x & 0xF) as usize;
            let local_y = (pos.y & 0xF) as usize;
            let local_z = (pos.z & 0xF) as usize;

            let old_block = palette.get(local_x, local_y, local_z);
            if entry.block == old_block {
                // Skip unchanged blocks which may occur with older versions of Minecraft
                continue;
            }

            palette.set(local_x, local_y, local_z, entry.block);

            if entry.block == AIR_BLOCK_STATE {
                // Item frames are entities on Java but a block entity on Bedrock. If an
                // item frame is still occupying this now-air position, refresh the frame
                // instead of treating this as a generic block change.
                let item_frame = session
                    .item_frame_cache()
                    .read()
                    .get(&ItemFrameBlockPos::new(pos.x, pos.y, pos.z))
                    .cloned();
                if let Some(item_frame) = item_frame {
                    item_frame.update_block(session, true);
                    continue;
                }
            }

            // Matches Java's `blockState.block().updateBlock(...)` fallback for specialized
            // `Block` subclasses (chests, shulker boxes, beds, lecterns) - `continue`s instead
            // of batching the entry, sending its own single `UpdateBlockPacket` + waterlogged
            // layer + block-entity tag resend the same way the single-block-update path does.
            // Deliberately does NOT call `block_update::update_block` (it re-acquires
            // `session.chunk_cache()`'s write lock internally, which this loop is already
            // holding via `palette` - see the module-level doc comment "Known gap: per-block-
            // class special handling" for why); every function called below is confirmed not to
            // touch that lock.
            if block_update::is_specially_handled_block_state(entry.block) {
                let single_pos = block_update::BlockPosition::new(pos.x, pos.y, pos.z);
                if !block_update::lectern_update_guard(session, &single_pos, entry.block) {
                    let bedrock_block_id = mappings
                        .as_ref()
                        .map(|m| m.get_bedrock_block(entry.block).runtime_id as u32)
                        .unwrap_or(0);
                    block_update::send_update_block_packet(session, &single_pos, bedrock_block_id);
                    block_update::send_waterlogged_update(session, &single_pos, entry.block);
                    block_update::resend_bedrock_only_block_entity_tag(session, &single_pos, entry.block);
                }
                continue;
            }

            // Skull is gone
            session.skull_cache().write().remove_skull(&SkullBlockPos::new(pos.x, pos.y, pos.z));

            let bedrock_runtime_id = mappings
                .as_ref()
                .map(|m| m.get_bedrock_block(entry.block).runtime_id as u32)
                .unwrap_or(0);

            standard_blocks.push(SubChunkBlockChangeEntry::new(
                pos.x,
                pos.y,
                pos.z,
                bedrock_runtime_id,
                FLAG_ALL,
            ));

            let is_waterlogged = waterlogged_states.get(&entry.block).unwrap_or(false);
            let was_waterlogged = waterlogged_states.get(&old_block).unwrap_or(false);
            if was_waterlogged != is_waterlogged {
                let layer_runtime_id = if is_waterlogged {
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

        drop(chunk_cache);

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

    #[test]
    fn test_flag_all_matches_update_block_flag_bits() {
        use bedrock_protocol_rs::packet::UpdateBlockFlag;
        assert_eq!(
            FLAG_ALL,
            UpdateBlockFlag::Neighbors.bit() | UpdateBlockFlag::Network.bit()
        );
    }
}
