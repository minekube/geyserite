//! Dimension utility functions
//!
//! Ported from: org/geysermc/geyser/util/DimensionUtils.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/DimensionUtils.java
//!
//! Switches the client between dimensions.

use std::sync::Arc;

use bedrock_protocol_rs::packet::{
    ChangeDimensionPacket, ChunkRadiusUpdatedPacket, MobEffectPacket, PlayerActionPacket, PlayerActionType,
    StopSoundPacket,
};
use bedrock_protocol_rs::types::Vector3f;
use geyserite_api::CameraData;

use crate::entity::Vec3f;
use crate::level::bedrock_dimension::{
    bedrock_nether_id, is_custom_bedrock_nether_id, DEFAULT_NETHER_ID, END_ID, NETHER_IDENTIFIER, OVERWORLD_ID,
};
use crate::level::effect_type::EffectType;
use crate::level::JavaDimension;
use crate::session::GeyserSession;
use crate::util::chunk::send_empty_chunks;

/// Fog ID for the Nether
pub const BEDROCK_FOG_HELL: &str = "minecraft:fog_hell";

/// Brings the client into a dimension and forgets everything of the previous one
pub fn switch_dimension(session: &GeyserSession, dimension: Arc<JavaDimension>) {
    let previous = session.dimension_type();
    let is_nether_like = dimension.is_nether_like;

    session.chunk_cache().write().clear();
    if let Some(origin) = session.origin() {
        origin.forget_world();
    }
    session.remove_all_entities();
    session.camera_view().on_dimension_change();
    session.item_frame_cache().write().clear();
    session.lodestone_cache().write().clear();
    session.piston_cache().write().clear();
    session.skull_cache().write().clear(session);
    session.block_break_handler().reset();

    change_dimension(session, dimension.bedrock_id);
    session.set_dimension_type(dimension);

    // Effects are re-sent from the server
    let player_id = session.player_entity().geyser_id();
    let effects = session.effect_cache().read().entity_effects().clone();
    for effect in effects {
        session.send_packet(&MobEffectPacket::remove(player_id, EffectType::from_java_effect(effect).bedrock_id()));
    }
    session.effect_cache().write().reset_effects();

    // Always reset weather, as it sometimes suddenly starts raining.
    // See https://github.com/GeyserMC/Geyser/issues/3679
    session.update_rain(0.0);
    session.update_thunder(0.0);

    finalize_dimension_switch(session);

    // With the workaround for building above the bedrock of the nether, the client thinks that it's
    // in the end. The fog hides that.
    if is_custom_bedrock_nether_id() {
        if is_nether_like {
            session.send_fog(&[BEDROCK_FOG_HELL]);
        } else if previous.is_some_and(|previous| previous.is_nether_like) {
            session.remove_fog(&[BEDROCK_FOG_HELL]);
        }
    }
}

/// Switch dimensions without clearing internal logic
pub fn fast_switch_dimension(session: &GeyserSession, bedrock_dimension: i32) {
    change_dimension(session, bedrock_dimension);
    finalize_dimension_switch(session);
}

fn change_dimension(session: &GeyserSession, bedrock_dimension: i32) {
    if session.server_render_distance() > 32 && !session.emulate_post_1_13_logic() {
        // The server-sided view distance wasn't a thing until Minecraft Java 1.14
        // So ViaVersion compensates by sending a "view distance" of 64
        // That's fine, except when the actual view distance sent from the server is five chunks
        // The client locks up when switching dimensions, expecting more chunks than it's getting
        // To solve this, we cap at 32 unless we know that the render distance actually exceeds 32
        // Also, as of 1.19: PS4 crashes with a ChunkRadiusUpdatedPacket too large
        session.send_packet(&ChunkRadiusUpdatedPacket { radius: 32 });
        // Will be re-adjusted on spawn
    }

    let y = f32::from(i16::MAX);
    let position = Vector3f::new(0.0, y, 0.0);
    session.send_packet(&ChangeDimensionPacket::new(bedrock_dimension, position, true));
    session.set_bedrock_dimension(bedrock_dimension);

    let player = session.player_entity();
    player.set_position(session, Vec3f::new(0.0, y, 0.0));
    player.base().set_motion(Vec3f::zero());
    player.set_last_tick_end_velocity(Vec3f::zero());
    session.set_spawned(false);
    session.set_last_chunk_position(None);
}

fn finalize_dimension_switch(session: &GeyserSession) {
    // Let the Java server handle the portal travel sound
    session.send_packet(&StopSoundPacket::stop_all());

    // Kind of silly but Bedrock 1.19.50 and later requires an acknowledgement after the
    // initial chunks are sent, prior to the client acknowledgement
    // Note: send this before chunks are sent. Fixed https://github.com/GeyserMC/Geyser/issues/3421
    let player = session.player_entity();
    session.send_packet(&PlayerActionPacket::new(player.geyser_id(), PlayerActionType::DimensionChangeSuccess));

    // The client wants sections sent to it before it can successfully respawn
    let position = player.base().position();
    send_empty_chunks(session, position.x.floor() as i32, position.z.floor() as i32, 3, true);
}

/// The Bedrock dimension for the identifier of a Java dimension type
pub fn java_to_bedrock(java_dimension: &str) -> i32 {
    match java_dimension {
        NETHER_IDENTIFIER => bedrock_nether_id(),
        "minecraft:the_end" => END_ID,
        _ => OVERWORLD_ID,
    }
}

/// The dimension to send a client to first, if it is in the right one already. It ignores a switch
/// to the same dimension.
pub fn get_temporary_dimension(current_bedrock_dimension: i32, new_bedrock_dimension: i32) -> i32 {
    if is_custom_bedrock_nether_id() {
        // Prevents rare instances of Bedrock locking up
        return if new_bedrock_dimension == END_ID { OVERWORLD_ID } else { END_ID };
    }
    // Check current Bedrock dimension and not just the Java dimension.
    // Fixes rare instances like https://github.com/GeyserMC/Geyser/issues/3161
    if current_bedrock_dimension == OVERWORLD_ID {
        DEFAULT_NETHER_ID
    } else {
        OVERWORLD_ID
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_java_to_bedrock_overworld() {
        assert_eq!(java_to_bedrock("minecraft:overworld"), OVERWORLD_ID);
    }

    #[test]
    fn test_java_to_bedrock_end() {
        assert_eq!(java_to_bedrock("minecraft:the_end"), END_ID);
    }

    #[test]
    fn test_java_to_bedrock_unknown() {
        assert_eq!(java_to_bedrock("minecraft:custom_dim"), OVERWORLD_ID);
    }
}
