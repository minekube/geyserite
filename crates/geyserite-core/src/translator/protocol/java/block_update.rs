//! Java block update translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaBlockUpdateTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaBlockUpdateTranslator.java
//!
//! This translator handles single block updates from the Java server and converts
//! them to Bedrock UpdateBlockPacket.

use crate::level::block::BlockState;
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

        // With Erosion the server tells when to play the sound of a placed block, and it already has
        // the new block. Otherwise the sound only plays if the block really changed.
        let placed = !session.erosion().is_active()
            && session.get_block_at(pos.x, pos.y, pos.z) != java_block_state;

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
        if placed {
            check_place_sound(session, &pos, java_block_state);
        }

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

    // Something else may have changed the block in the meantime
    let item = BlockState::from_java_id(java_block_state)
        .block()
        .and_then(|block| block.item_identifier())
        .and_then(|item| Some(session.item_mappings().get_by_identifier(&item)?.java_id));
    if item.is_none() || item != session.last_block_placed_item_id() {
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

#[cfg(test)]
mod tests {
    use bedrock_protocol_rs::packet::LevelSoundEventPacket;
    use geyserite_protocol_java::packets::clientbound::BlockChangeEntry;

    use super::*;
    use crate::level::block::java_block::JavaBlock;
    use crate::translator::protocol::bedrock::player_auth_input::tests::standing_player;

    fn stone() -> i32 {
        JavaBlock::by_identifier("minecraft:stone").unwrap().states().next().unwrap().java_id()
    }

    fn update(session: &GeyserSession, block: i32) {
        let entry = BlockChangeEntry { position: BlockPos { x: 1, y: 70, z: 2 }, block };
        JavaBlockUpdateTranslator.translate(session, ClientboundBlockUpdatePacket { entry });
    }

    #[tokio::test]
    async fn only_a_block_that_changes_sounds_like_it_was_placed() {
        let session = standing_player().await;
        session.set_last_block_place_position(Some((1, 70, 2)));
        let item = session.item_mappings().get_by_identifier("minecraft:stone").unwrap().java_id;
        session.set_last_block_placed_item_id(Some(item));

        update(&session, 0);
        assert!(session.take_sent::<LevelSoundEventPacket>().is_empty());
        assert_eq!(session.last_block_place_position(), Some((1, 70, 2)));

        update(&session, stone());
        assert_eq!(session.take_sent::<LevelSoundEventPacket>().len(), 1);
        assert_eq!(session.last_block_place_position(), None);
    }
}
