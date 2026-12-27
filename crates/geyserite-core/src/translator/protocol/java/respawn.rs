//! Java respawn translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaRespawnTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaRespawnTranslator.java
//!
//! Handles respawn/dimension change packets from the Java server.

use std::sync::Arc;

use geyserite_protocol_java::packets::clientbound::ClientboundRespawnPacket;

use crate::entity::Vec3f;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use crate::util::chunk::load_dimension;
use crate::util::dimension::{fast_switch_dimension, get_temporary_dimension, switch_dimension};

/// Lets the player respawn, after a death or in another world
pub struct JavaRespawnTranslator;

impl PacketTranslator<ClientboundRespawnPacket> for JavaRespawnTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundRespawnPacket) {
        let player = session.player_entity();
        let spawn_info = packet.spawn_info;

        if !packet.keep_metadata {
            player.reset_metadata(session);
        }
        if !packet.keep_attribute_modifiers {
            player.reset_attributes(session);
        }

        session.set_spawned(false);
        player.base().set_motion(Vec3f::zero());
        player.set_last_tick_end_velocity(Vec3f::zero());

        player.set_health(player.max_health());
        player.remember_health();

        session.set_current_inventory(None);
        session.set_closing_inventory(false);

        player.set_last_death_position(session, spawn_info.last_death_pos.as_ref());
        player.update_bedrock_metadata(session);

        session.change_game_mode(spawn_info.game_mode);

        if session.is_raining() {
            session.update_rain(0.0);
        }
        if session.is_thunder() {
            session.update_thunder(0.0);
        }

        let current_dimension = session.dimension_type();
        let new_dimension = session.dimension_type_by_id(spawn_info.dimension);
        let (Some(current_dimension), Some(new_dimension)) = (current_dimension, new_dimension)
        else {
            tracing::error!("Respawn in the unknown dimension type {}", spawn_info.dimension);
            return;
        };
        // Two types can have the same content, such as the overworld and its caves, and are still two worlds
        if !Arc::ptr_eq(&current_dimension, &new_dimension) || spawn_info.world_name != session.world_name() {
            // Switching to a new world (based off the world name change or new dimension)
            let new_id = new_dimension.bedrock_id;
            if current_dimension.bedrock_id == new_id {
                // The client ignores a switch to the same dimension
                let fake_dimension = get_temporary_dimension(current_dimension.bedrock_id, new_id);
                fast_switch_dimension(session, fake_dimension);
            }
            session.set_world_name(spawn_info.world_name);
            session.world_cache().reset_time_parameters(session);
            switch_dimension(session, new_dimension);
            load_dimension(session);
        }

        session.send_player_loaded();
    }
}
