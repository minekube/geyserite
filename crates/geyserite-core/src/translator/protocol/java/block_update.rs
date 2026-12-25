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
use geyserite_protocol_java::packets::BlockPos;

/// Translator for Java block update packets
pub struct JavaBlockUpdateTranslator;

impl PacketTranslator<ClientboundBlockUpdatePacket> for JavaBlockUpdateTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundBlockUpdatePacket) {
        let pos = packet.entry.position;
        let java_block_state = packet.entry.block;

        tracing::trace!(
            "Block update at ({}, {}, {}): Java state {}",
            pos.x, pos.y, pos.z, java_block_state
        );

        // Matches Java's `session.getWorldCache().updateServerCorrectBlockState(pos, packet.getEntry().getBlock());`
        // - clears any unverified prediction for this position, applies the "currently broken
        // position" hack, then updates the block.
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

/// Check if we should play a block place sound
///
/// The Java server doesn't send block place sounds, so we need to
/// generate them client-side when we detect the block placement.
///
/// Based on JavaBlockUpdateTranslator.checkPlaceSound()
fn check_place_sound(session: &GeyserSession, pos: &BlockPos, java_block_state: i32) {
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
    let bedrock_block_id = session.bedrock_block_id(java_block_state);

    // Send the place sound packet
    let sound_packet = LevelSoundEventPacket {
        sound: sound_events::PLACE,
        position: Vector3f::new(pos.x as f32, pos.y as f32, pos.z as f32),
        extra_data: bedrock_block_id as i32,
        identifier: ":".to_string(), // Geyser uses ":" as default identifier
        baby_sound: false,
        relative_volume_disabled: false,
        entity_unique_id: 0,
        fire_at_position: None,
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
/// Based on `JavaBlockUpdateTranslator#checkInteract`:
/// ```java
/// private void checkInteract(GeyserSession session, ClientboundBlockUpdatePacket packet) {
///     Vector3i lastInteractPos = session.getLastInteractionBlockPosition();
///     if (lastInteractPos == null || !session.isInteracting()) {
///         return;
///     }
///     if (lastInteractPos does not match packet position) {
///         return;
///     }
///     BlockState state = BlockState.of(packet.getEntry().getBlock());
///     session.setInteracting(false);
///     BlockSoundInteractionTranslator.handleBlockInteraction(session, lastInteractPos.toFloat(), state);
/// }
/// ```
fn check_interact_sound(session: &GeyserSession, pos: &BlockPos, java_block_state: i32) {
    use crate::registry::BlockRegistries;
    use crate::translator::sound::{handle_block_interaction, InteractionBlockState};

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

    // Matches Java's `BlockState.of(packet.getEntry().getBlock())` - see
    // `InteractionBlockState`'s doc comment for why this port uses the block's base Java
    // identifier rather than a fully property-annotated `state.toString()`.
    let identifier = BlockRegistries::java_blocks()
        .get(&java_block_state)
        .map(|mapping| mapping.identifier.clone())
        .unwrap_or_default();

    let state = InteractionBlockState {
        java_block_state,
        identifier,
    };

    handle_block_interaction(session, (pos.x as f32, pos.y as f32, pos.z as f32), &state);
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
