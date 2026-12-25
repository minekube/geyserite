//! Java login translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaLoginTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaLoginTranslator.java
//!
//! Handles the Login (Join Game) packet from the Java server.
//! This is the initial packet that tells the client they've joined the game.

use bedrock_protocol_rs::packet::{GameRuleData, GameRulesChangedPacket};
use geyserite_api::{AuthType, CameraData};
use geyserite_protocol_java::packets::clientbound::ClientboundLoginPacket;

use crate::downstream_lifecycle_diagnostic::{
    record_downstream_lifecycle, DownstreamLifecycleEvent,
};
use crate::erosion;
use crate::geyser::Geyser;
use crate::level::bedrock_dimension::is_custom_bedrock_nether_id;
use crate::session::GeyserSession;
use crate::translator::protocol::java::custom_payload::channels;
use crate::translator::PacketTranslator;
use crate::util::chunk::load_dimension;
use crate::util::dimension::{
    fast_switch_dimension, get_temporary_dimension, switch_dimension, BEDROCK_FOG_HELL,
};

/// Brings the player into the world of a Java server, the first one or another one
pub struct JavaLoginTranslator;

impl PacketTranslator<ClientboundLoginPacket> for JavaLoginTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundLoginPacket) {
        record_downstream_lifecycle(DownstreamLifecycleEvent::GameLoginSeen);

        let player = session.player_entity();
        player.base().set_entity_id(packet.entity_id);

        let spawn_info = packet.spawn_info;
        let new_dimension = session.registry_cache().read().dimension_by_id(spawn_info.dimension);
        let Some(new_dimension) = new_dimension else {
            tracing::error!("The server uses the unknown dimension type {}", spawn_info.dimension);
            return;
        };

        // If the player is already initialized and a join game packet is sent, they
        // are swapping servers
        if session.is_spawned() {
            let current = session.bedrock_dimension();
            if current == new_dimension.bedrock_id {
                // The player's current dimension and new dimension are the same
                // We want a dimension switch to clear old chunks out, so switch to a dimension that
                // isn't the one we're currently in. Another one will be required to switch back
                let fake_dimension = get_temporary_dimension(current, new_dimension.bedrock_id);
                fast_switch_dimension(session, fake_dimension);
            }

            session.boss_bar_cache().remove_all(session);
            // Remove extra hearts, hunger, etc.
            player.reset_attributes(session);
            player.reset_metadata(session);

            // Reset inventories; just in case
            session.set_current_inventory(None);
            session.set_pending_or_current_bedrock_inventory_id(-1);
            session.set_closing_inventory(false);

            session.clear_waypoints();
            session.camera_view().on_server_switch();
        }

        session.set_dimension_type(new_dimension.clone());
        session.set_world_name(spawn_info.world_name);
        session.set_levels(packet.world_names);

        let needs_spawn_packet = !session.sent_spawn_packet();
        if needs_spawn_packet {
            // The player has yet to spawn so let's do that using some of the information in this
            // Java packet
            session.set_game_mode(spawn_info.game_mode.id() as u32);
            session.set_bedrock_dimension(new_dimension.bedrock_id);
            session.connect();
            // It is now safe to send these packets
            session.send_post_start_game_packets();
        } else {
            session.change_game_mode(spawn_info.game_mode);
        }

        player.set_last_death_position(spawn_info.last_death_pos.as_ref());
        player.update_bedrock_metadata(session);

        // Send if client should show respawn screen
        session.send_packet(&GameRulesChangedPacket {
            game_rules: vec![GameRuleData::bool_rule(
                "doimmediaterespawn",
                !packet.enable_respawn_screen,
            )],
        });

        session.set_reduced_debug_info(packet.reduced_debug_info);

        session.set_server_render_distance(packet.view_distance);
        // Send this again now that we know the server render distance
        // as the bedrock client isn't required to send a render distance
        session.send_java_client_settings();

        let is_floodgate = Geyser::try_instance()
            .is_some_and(|geyser| geyser.config().remote.auth_type == AuthType::Floodgate);
        if is_floodgate {
            let data = channels::FLOODGATE.join("\0");
            session.send_downstream_plugin_message("minecraft:register", data.as_bytes());
        }
        let erosion = erosion::packet::PLUGIN_MESSAGE.as_bytes();
        session.send_downstream_plugin_message("minecraft:register", erosion);
        session.register_plugin_channels();

        if session.bedrock_dimension() != new_dimension.bedrock_id {
            switch_dimension(session, new_dimension);
        } else if is_custom_bedrock_nether_id() && new_dimension.is_nether_like {
            // If the player is spawning into the "fake" nether, send them some fog
            session.send_fog(&[BEDROCK_FOG_HELL]);
        }
        load_dimension(session);

        if !needs_spawn_packet {
            session.send_player_loaded();
        }
    }
}
