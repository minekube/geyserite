//! Java block update translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaBlockUpdateTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaBlockUpdateTranslator.java
//!
//! This translator handles single block updates from the Java server and converts
//! them to Bedrock UpdateBlockPacket.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

// Re-export protocol types for use by java_handler
pub use geyserite_protocol_java::packets::ClientboundBlockUpdatePacket;

/// A block position entry (internal type for update logic)
#[derive(Debug, Clone, Copy)]
pub struct BlockPosition {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl BlockPosition {
    pub fn new(x: i32, y: i32, z: i32) -> Self {
        Self { x, y, z }
    }

    /// Convert from protocol BlockPos
    pub fn from_protocol(pos: &geyserite_protocol_java::packets::BlockPos) -> Self {
        Self {
            x: pos.x,
            y: pos.y,
            z: pos.z,
        }
    }
}

/// A block change entry used in section updates
#[derive(Debug, Clone, Copy)]
pub struct BlockEntry {
    pub position: BlockPosition,
    pub block: i32,
}

impl BlockEntry {
    pub fn new(position: BlockPosition, block: i32) -> Self {
        Self { position, block }
    }
}

/// Translator for Java block update packets
pub struct JavaBlockUpdateTranslator;

impl PacketTranslator<ClientboundBlockUpdatePacket> for JavaBlockUpdateTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundBlockUpdatePacket) {
        let pos = BlockPosition::from_protocol(&packet.entry.position);
        let java_block_state = packet.entry.block;

        tracing::trace!(
            "Block update at ({}, {}, {}): Java state {}",
            pos.x, pos.y, pos.z, java_block_state
        );

        // Matches Java's `session.getWorldCache().updateServerCorrectBlockState(pos, packet.getEntry().getBlock());`
        // - clears any unverified prediction for this position, applies the "currently broken
        // position" hack, then updates the block via the shared `update_block()` logic below.
        session.world_cache().update_server_correct_block_state(
            session,
            (pos.x, pos.y, pos.z),
            java_block_state,
        );

        // Check for block place sound
        // This is needed because Bedrock expects the client to play sounds
        // but Java servers don't send them for player-placed blocks
        check_place_sound(session, &pos, java_block_state);

        // Check for block interaction sounds
        check_interact_sound(session, &pos, java_block_state);
    }
}

/// Update a block at the given position
///
/// This is the core block update logic shared between single block updates, section block
/// updates, `WorldCache::update_server_correct_block_state`'s prediction rollback, and
/// `WorldCache::end_predictions_up_to`'s rollback. It:
/// 1. Updates the chunk cache with the new block state
/// 2. Sends the main block layer update to Bedrock
/// 3. Sends the waterlogged layer update if applicable
///
/// Based on Java Geyser's `ChunkUtils.updateBlock()`. Callers that go through
/// `WorldCache::update_server_correct_block_state` (the single-block-update path) additionally
/// get `WorldCache`'s prediction-map bookkeeping and the `BlockBreakHandler` "currently broken
/// position" hack applied first - see that method's doc comment.
///
/// Also ports the per-block-type dispatch from Java's `BlockState#block()#updateBlock()`
/// virtual call (see
/// `upstream/GeyserMC/Geyser/core/src/main/java/org/geysermc/geyser/level/block/type/Block.java`):
/// base `Block#updateBlock` just sends the generic packets this function always sends, but
/// specific block types can override it. Currently only `LecternBlock`'s override is ported
/// (see `lectern_update_guard` / `resend_bedrock_only_block_entity_tag` below) since it's the
/// only one anything in this port depends on; see those functions' docs for exact scope.
pub fn update_block(session: &GeyserSession, pos: &BlockPosition, java_block_state: i32) {
    // Update the chunk cache with the new block state.
    //
    // Matches Java's `ChunkUtils.updateBlock()`, which does this *after* the client-side
    // dispatch below (`updateBlockClientSide`) unconditionally - i.e. even when that dispatch
    // decides to skip sending anything to the client, the chunk cache still gets the new state.
    {
        let mut chunk_cache = session.chunk_cache().write();
        chunk_cache.set_block_at(pos.x, pos.y, pos.z, java_block_state);
    }

    if lectern_update_guard(session, pos, java_block_state) {
        // Matches `LecternBlock#updateBlock`'s early return: while this lectern is the open
        // inventory, skip the client-side update entirely (both the generic block update and
        // the block-entity tag resend below) - it'll be sent once the lectern is closed instead
        // (see `crate::translator::inventory::lectern::LecternInventoryTranslator::close_inventory`).
        return;
    }

    // Convert Java block state to Bedrock block ID
    let bedrock_block_id = java_to_bedrock_block(java_block_state);

    // Send UpdateBlockPacket to Bedrock client (layer 0 - main block)
    send_update_block_packet(session, pos, bedrock_block_id);

    // Send waterlogged layer update (layer 1 - liquid)
    // This handles waterlogged blocks by placing water in the liquid layer
    send_waterlogged_update(session, pos, java_block_state);

    // Matches Java's `BedrockChunkWantsBlockEntityTag` block types (see
    // `org/geysermc/geyser/translator/level/block/entity/BedrockChunkWantsBlockEntityTag.java`)
    // that override `updateBlock` to resend their Bedrock-only block-entity NBT after every
    // Java state change, since Bedrock treats them as block entities but Java (mostly) doesn't.
    resend_bedrock_only_block_entity_tag(session, pos, java_block_state);
}

/// Guard against sending a client-side update for a lectern that's currently the open inventory.
///
/// Ported from the early-return in `LecternBlock#updateBlock`:
/// ```java
/// if (session.getOpenInventory() instanceof LecternContainer container) {
///     if (Objects.equals(container.getHolderPosition(), position)) {
///         // We'll update the block once we close the lectern
///         return;
///     }
/// }
/// ```
/// This is the actual fix for the "visual bugs with lectern closing" issue from
/// GeyserMC/Geyser@95d5b390b: without it, a block update arriving while the lectern GUI is open
/// would stomp the fake "closing" tag Geyser is displaying.
///
/// Returns `false` for any block state that isn't a lectern (i.e. every other block type keeps
/// going through the normal generic-update path).
fn lectern_update_guard(session: &GeyserSession, pos: &BlockPosition, java_block_state: i32) -> bool {
    use crate::registry::BlockRegistries;

    if BlockRegistries::lectern_has_book().get(&java_block_state).is_none() {
        return false;
    }

    let open_inventory = session.open_inventory();
    match open_inventory.as_ref() {
        Some(holder) => {
            let inventory = holder.inventory();
            lectern_guard_matches(
                inventory.is_lectern(),
                inventory.holder_position(),
                (pos.x, pos.y, pos.z),
            )
        }
        None => false,
    }
}

/// Pure decision logic for [`lectern_update_guard`], split out so it's testable without a full
/// `GeyserSession`/`Inventory`. Matches Java's `session.getOpenInventory() instanceof
/// LecternContainer container && Objects.equals(container.getHolderPosition(), position)`.
fn lectern_guard_matches(
    open_inventory_is_lectern: bool,
    open_inventory_holder_pos: (i32, i32, i32),
    update_pos: (i32, i32, i32),
) -> bool {
    open_inventory_is_lectern && open_inventory_holder_pos == update_pos
}

/// Resends the Bedrock-only block-entity NBT for block types that need it after every Java
/// state change.
///
/// Ported from `LecternBlock#updateBlock`'s call to `BlockEntityUtils.updateBlockEntity` after
/// `super.updateBlock(...)`. Java also has `FlowerPotBlock#updateBlock` doing the same thing for
/// flower pots, but nothing in this port depends on that yet (flower pot tag building isn't
/// ported - see `crate::level::block::types::FlowerPotBlock`), so it's intentionally not wired
/// up here; add it the same way as lecterns below if/when something needs it.
fn resend_bedrock_only_block_entity_tag(
    session: &GeyserSession,
    pos: &BlockPosition,
    java_block_state: i32,
) {
    use crate::registry::BlockRegistries;
    use crate::translator::inventory::lectern::get_base_lectern_tag;
    use crate::util::block_entity_utils::update_block_entity;

    if let Some(has_book) = BlockRegistries::lectern_has_book().get(&java_block_state) {
        let pos_tuple = (pos.x, pos.y, pos.z);
        let tag = get_base_lectern_tag(pos_tuple, has_book);
        update_block_entity(session, &tag, pos_tuple);
    }
}

/// Convert Java block state ID to Bedrock block runtime ID
///
/// Uses the block mappings from BlockRegistries when available,
/// falls back to identity mapping (incorrect but allows basic testing).
fn java_to_bedrock_block(java_state: i32) -> u32 {
    use crate::registry::BlockRegistries;

    // Air is typically 0 in both systems
    if java_state == 0 {
        return 0;
    }

    // Try to get proper mapping from block registries
    if let Some(mappings) = BlockRegistries::get_default_mappings() {
        return mappings.get_bedrock_block_id(java_state) as u32;
    }

    // Fallback: just use the java state as bedrock (incorrect but allows basic testing)
    // This will be wrong but won't crash - blocks will just look wrong
    tracing::trace!(
        "Block registry not loaded, using fallback mapping for Java state {}",
        java_state
    );
    java_state as u32
}

/// Send UpdateBlockPacket to the Bedrock client
fn send_update_block_packet(session: &GeyserSession, pos: &BlockPosition, bedrock_block_id: u32) {
    use bedrock_protocol_rs::packet::UpdateBlockPacket;

    // Layer 0 is the main block layer, with FLAG_ALL (Neighbors | Network)
    let update_packet = UpdateBlockPacket::new(pos.x, pos.y, pos.z, bedrock_block_id);

    session.send_packet(&update_packet);
}

/// Send UpdateBlockPacket for the waterlogged layer
fn send_waterlogged_update(
    session: &GeyserSession,
    pos: &BlockPosition,
    java_state: i32,
) {
    use crate::registry::BlockRegistries;
    use bedrock_protocol_rs::packet::UpdateBlockPacket;

    // Check if this block state is waterlogged
    let is_waterlogged = BlockRegistries::waterlogged_states()
        .get(&java_state)
        .unwrap_or(false);

    // Get water block runtime ID (or air if not waterlogged)
    let water_runtime_id = if is_waterlogged {
        if let Some(mappings) = BlockRegistries::get_default_mappings() {
            mappings.bedrock_water_id as u32
        } else {
            0 // Air fallback
        }
    } else {
        0 // Air for non-waterlogged blocks
    };

    // Layer 1 is for waterlogged blocks (liquid layer)
    let update_packet = UpdateBlockPacket::waterlog(pos.x, pos.y, pos.z, water_runtime_id);

    session.send_packet(&update_packet);
}

/// Check if we should play a block place sound
///
/// The Java server doesn't send block place sounds, so we need to
/// generate them client-side when we detect the block placement.
///
/// Based on JavaBlockUpdateTranslator.checkPlaceSound()
fn check_place_sound(session: &GeyserSession, pos: &BlockPosition, java_block_state: i32) {
    use bedrock_protocol_rs::packet::{
        sound_events, LevelSoundEventPacket,
    };
    use bedrock_protocol_rs::types::Vector3f;

    // Check if we have a pending block place
    let last_place_pos = session.last_block_place_position();
    let last_place_pos = match last_place_pos {
        Some(p) => p,
        None => return,
    };

    // Check if the position matches
    if last_place_pos.0 != pos.x || last_place_pos.1 != pos.y || last_place_pos.2 != pos.z {
        return;
    }

    // We need to check if the item being held matches the block being placed
    // This prevents playing a sound for a different block type
    let last_item_id = session.last_block_placed_item_id();

    // Get the item ID from the placed block state
    // Check if the held item matches the placed block's item form
    let placed_item_matches = if let Some(held_item_id) = last_item_id {
        // Look up the block state to get its item form
        // Based on Java: BlockState.of(block).block().asItem()
        use crate::registry::BlockRegistries;
        if let Some(mappings) = BlockRegistries::get_default_mappings() {
            // Get the block's item ID from its block state
            // The block's item form typically has the same base identifier
            let bedrock_block = mappings.get_bedrock_block(java_block_state);
            let block_id = &bedrock_block.identifier;

            // Extract the base block name without properties
            let base_name = if let Some(bracket_pos) = block_id.find('[') {
                &block_id[..bracket_pos]
            } else {
                block_id.as_str()
            };

            // Get the item mapping for this block
            // Most blocks have an item with the same identifier
            if let Some(item_mappings) = crate::registry::ItemRegistries::get_default_mappings() {
                if let Some(item) = item_mappings.get_by_identifier(base_name) {
                    item.java_id == held_item_id
                } else {
                    // No item mapping found, assume match for common blocks
                    true
                }
            } else {
                true
            }
        } else {
            true
        }
    } else {
        false
    };

    if !placed_item_matches {
        session.set_last_block_place_position(None);
        session.set_last_block_placed_item_id(None);
        return;
    }

    // Get the Bedrock block ID for the sound extra data
    let bedrock_block_id = java_to_bedrock_block(java_block_state);

    // Send the place sound packet
    let sound_packet = LevelSoundEventPacket {
        sound: sound_events::PLACE,
        position: Vector3f::new(pos.x as f32, pos.y as f32, pos.z as f32),
        extra_data: bedrock_block_id as i32,
        identifier: ":".to_string(), // Geyser uses ":" as default identifier
        baby_sound: false,
        relative_volume_disabled: false,
        entity_unique_id: 0,
    };

    session.send_packet(&sound_packet);

    tracing::trace!(
        "Played block place sound at ({}, {}, {}) with block ID {}",
        pos.x,
        pos.y,
        pos.z,
        bedrock_block_id
    );

    // Clear the pending place state
    session.set_last_block_place_position(None);
    session.set_last_block_placed_item_id(None);
}

/// Check if we should play a block interaction sound
///
/// Some blocks (like doors, trapdoors, buttons) make sounds when interacted with.
///
/// Based on JavaBlockUpdateTranslator.checkInteract() and BlockSoundInteractionTranslator
fn check_interact_sound(session: &GeyserSession, pos: &BlockPosition, java_block_state: i32) {
    use bedrock_protocol_rs::packet::LevelSoundEventPacket;
    use bedrock_protocol_rs::types::Vector3f;

    // Check if player is interacting
    if !session.is_interacting() {
        return;
    }

    let last_interact_pos = session.last_interaction_block_position();

    // Check if the position matches
    if last_interact_pos.0 != pos.x || last_interact_pos.1 != pos.y || last_interact_pos.2 != pos.z
    {
        return;
    }

    // Clear interaction state
    session.set_interacting(false);

    // Get the sound to play based on the block type
    // In Java, this is handled by BlockSoundInteractionTranslator implementations
    // We parse block state properties (open, powered) from the block identifier
    let sound = get_interaction_sound(java_block_state);

    if let Some(sound_id) = sound {
        let sound_packet = LevelSoundEventPacket {
            sound: sound_id,
            position: Vector3f::new(pos.x as f32 + 0.5, pos.y as f32 + 0.5, pos.z as f32 + 0.5),
            extra_data: java_to_bedrock_block(java_block_state) as i32,
            identifier: ":".to_string(),
            baby_sound: false,
            relative_volume_disabled: false,
            entity_unique_id: 0,
        };

        session.send_packet(&sound_packet);

        tracing::trace!(
            "Played interaction sound {} at ({}, {}, {})",
            sound_id,
            pos.x,
            pos.y,
            pos.z
        );
    }
}

/// Parse block state properties from a block identifier
///
/// Block identifiers can contain properties in brackets, e.g.:
/// "minecraft:oak_door[facing=north,half=upper,hinge=left,open=true,powered=false]"
///
/// Returns a HashMap of property name -> value pairs.
fn parse_block_properties(identifier: &str) -> std::collections::HashMap<&str, &str> {
    let mut properties = std::collections::HashMap::new();

    // Find the properties section in brackets
    if let Some(start) = identifier.find('[') {
        if let Some(end) = identifier.find(']') {
            let props_str = &identifier[start + 1..end];
            for prop in props_str.split(',') {
                if let Some((key, value)) = prop.split_once('=') {
                    properties.insert(key.trim(), value.trim());
                }
            }
        }
    }

    properties
}

/// Get the interaction sound for a block state
///
/// Returns the sound event ID to play, or None if no sound should be played.
///
/// Based on Geyser's BlockSoundInteractionTranslator implementations:
/// - OpenableSoundInteractionTranslator (doors, trapdoors, fence gates)
/// - LeverSoundInteractionTranslator
/// - ButtonSoundInteractionTranslator
/// - ComparatorSoundInteractionTranslator
fn get_interaction_sound(java_block_state: i32) -> Option<u32> {
    use bedrock_protocol_rs::packet::sound_events;
    use crate::registry::BlockRegistries;

    // Try to get block identifier from registry
    let block_identifier = if let Some(mappings) = BlockRegistries::get_default_mappings() {
        let bedrock_block = mappings.get_bedrock_block(java_block_state);
        Some(bedrock_block.identifier.clone())
    } else {
        None
    };

    // If we have a block identifier, check what sound to play
    if let Some(ref id) = block_identifier {
        // Skip iron doors/trapdoors - they don't make these sounds
        if id.contains("iron_door") || id.contains("iron_trapdoor") {
            return None;
        }

        // Parse block properties to check "open" state
        let properties = parse_block_properties(id);
        let is_open = properties.get("open").map(|v| *v == "true").unwrap_or(false);

        // Check for openable blocks (doors, trapdoors, fence gates)
        // Based on OpenableSoundInteractionTranslator
        if id.contains("_door") && !id.contains("trapdoor") {
            // Regular doors
            return Some(if is_open {
                sound_events::DOOR_OPEN
            } else {
                sound_events::DOOR_CLOSE
            });
        }
        if id.contains("trapdoor") {
            return Some(if is_open {
                sound_events::TRAPDOOR_OPEN
            } else {
                sound_events::TRAPDOOR_CLOSE
            });
        }
        if id.contains("fence_gate") {
            return Some(if is_open {
                sound_events::FENCE_GATE_OPEN
            } else {
                sound_events::FENCE_GATE_CLOSE
            });
        }

        // Parse "powered" property for levers and buttons
        let is_powered = properties.get("powered").map(|v| *v == "true").unwrap_or(false);

        // Levers and buttons use POWER_ON/POWER_OFF
        // Based on LeverSoundInteractionTranslator and ButtonSoundInteractionTranslator
        if id.contains("lever") || id.contains("button") {
            return Some(if is_powered {
                sound_events::POWER_ON
            } else {
                sound_events::POWER_OFF
            });
        }
    }

    // No sound for this block type
    None
}

impl JavaBlockUpdateTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaBlockUpdateTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_block_position() {
        let pos = BlockPosition::new(10, 64, -20);
        assert_eq!(pos.x, 10);
        assert_eq!(pos.y, 64);
        assert_eq!(pos.z, -20);
    }

    #[test]
    fn test_java_to_bedrock_air() {
        assert_eq!(java_to_bedrock_block(0), 0);
    }

    #[test]
    fn test_parse_block_properties_empty() {
        let props = parse_block_properties("minecraft:stone");
        assert!(props.is_empty());
    }

    #[test]
    fn test_parse_block_properties_single() {
        let props = parse_block_properties("minecraft:lever[powered=true]");
        assert_eq!(props.get("powered"), Some(&"true"));
    }

    #[test]
    fn test_parse_block_properties_multiple() {
        let props = parse_block_properties(
            "minecraft:oak_door[facing=north,half=upper,hinge=left,open=true,powered=false]"
        );
        assert_eq!(props.get("facing"), Some(&"north"));
        assert_eq!(props.get("half"), Some(&"upper"));
        assert_eq!(props.get("hinge"), Some(&"left"));
        assert_eq!(props.get("open"), Some(&"true"));
        assert_eq!(props.get("powered"), Some(&"false"));
    }

    #[test]
    fn test_parse_block_properties_open_false() {
        let props = parse_block_properties("minecraft:iron_trapdoor[open=false]");
        assert_eq!(props.get("open"), Some(&"false"));
    }

    // --- lectern block-entity tag dispatch (BedrockChunkWantsBlockEntityTag) ---

    #[test]
    fn test_lectern_guard_matches_same_position() {
        assert!(lectern_guard_matches(true, (10, 64, -20), (10, 64, -20)));
    }

    #[test]
    fn test_lectern_guard_ignores_non_lectern_inventory() {
        // Some other container happens to be open at this exact position - Java's guard is an
        // `instanceof LecternContainer` check first, so a non-lectern container never blocks
        // the update even if positions match.
        assert!(!lectern_guard_matches(false, (10, 64, -20), (10, 64, -20)));
    }

    #[test]
    fn test_lectern_guard_ignores_different_position() {
        // A lectern GUI is open, but for a *different* lectern than the one being updated -
        // Java's `Objects.equals(container.getHolderPosition(), position)` must not match.
        assert!(!lectern_guard_matches(true, (10, 64, -20), (11, 64, -20)));
    }

    #[test]
    fn test_lectern_has_book_dispatch_end_to_end() {
        // Exercises the actual registry-backed dispatch used by `lectern_update_guard` and
        // `resend_bedrock_only_block_entity_tag`, without needing a full `GeyserSession`.
        use crate::registry::BlockRegistries;
        use crate::translator::inventory::lectern::get_base_lectern_tag;

        // A non-lectern Java block state must never be treated as a lectern.
        assert!(BlockRegistries::lectern_has_book().get(&1).is_none());

        // Simulate what `BlockRegistryPopulator::register_java_blocks` derives for two
        // lectern states (facing=north, has_book=true and facing=north, has_book=false -
        // see the derivation comment there), then confirm the tag built from that lookup
        // matches `LecternBlock#getBaseLecternTag`'s two branches (already covered in detail
        // by `crate::translator::inventory::lectern`'s own tests; this only checks the
        // has_book plumbing connects correctly end to end).
        BlockRegistries::lectern_has_book().insert(900_001, true);
        BlockRegistries::lectern_has_book().insert(900_002, false);

        let has_book = BlockRegistries::lectern_has_book().get(&900_001).unwrap();
        assert!(has_book);
        let tag = get_base_lectern_tag((1, 2, 3), has_book);
        match tag {
            nbtx::Value::Compound(ref c) => assert_eq!(c.get("hasBook"), Some(&nbtx::Value::Byte(1))),
            _ => panic!("expected compound tag"),
        }

        let has_book = BlockRegistries::lectern_has_book().get(&900_002).unwrap();
        assert!(!has_book);
        let tag = get_base_lectern_tag((1, 2, 3), has_book);
        match tag {
            nbtx::Value::Compound(ref c) => assert!(c.get("hasBook").is_none()),
            _ => panic!("expected compound tag"),
        }
    }
}
