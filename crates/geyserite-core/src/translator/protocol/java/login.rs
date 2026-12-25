//! Java login translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaLoginTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaLoginTranslator.java
//!
//! Handles the Login (Join Game) packet from the Java server.
//! This is the initial packet that tells the client they've joined the game.

use bedrock_protocol_rs::packet::{
    GameRuleData, GameRulesChangedPacket, GameRuleValue, SetPlayerGameTypePacket,
};

use geyserite_protocol_java::packets::clientbound::{ClientboundLoginPacket, GameMode};

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use crate::util::dimension::{get_temporary_dimension, java_to_bedrock};

/// Translates Java Login (Join Game) packets to Bedrock
///
/// This translator handles the initial login to a Java server,
/// setting up the player's state and sending the StartGamePacket to Bedrock.
pub struct JavaLoginTranslator;

impl PacketTranslator<ClientboundLoginPacket> for JavaLoginTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundLoginPacket) {
        crate::downstream_lifecycle_diagnostic::record_downstream_lifecycle(
            crate::downstream_lifecycle_diagnostic::DownstreamLifecycleEvent::GameLoginSeen,
        );
        tracing::debug!(
            "Received login packet: entity_id={}, hardcore={}, game_mode={:?}",
            packet.entity_id,
            packet.is_hardcore,
            packet.spawn_info.game_mode
        );

        // Set player entity ID on the player entity (via base())
        session.player_entity().base().set_entity_id(packet.entity_id);

        // Calculate new Bedrock dimension from Java dimension
        let new_bedrock_dimension = java_to_bedrock(&packet.spawn_info.world_name);

        // Convert Java GameMode to our game mode value
        let game_mode = match packet.spawn_info.game_mode {
            GameMode::Survival => 0,
            GameMode::Creative => 1,
            GameMode::Adventure => 2,
            GameMode::Spectator => 3,
        };
        session.set_game_mode(game_mode);

        // Store dimension info
        session.set_dimension(packet.spawn_info.world_name.clone());
        session.set_levels(packet.world_names.clone());

        // Check if we need to send the spawn packet (first login vs server switch)
        let needs_spawn_packet = !session.sent_spawn_packet();

        if needs_spawn_packet {
            // The player has yet to spawn, so send the StartGame packet
            tracing::debug!("Sending StartGame packet (first login)");

            // Set the Bedrock dimension before connecting
            session.set_bedrock_dimension(new_bedrock_dimension);

            // Call connect() which will send StartGamePacket and other init packets
            // IMPORTANT: connect() must be called BEFORE set_server_render_distance()
            // because ChunkRadiusUpdated must come AFTER StartGame
            session.connect();

            // Now it's safe to send queued packets that had to wait until after StartGame
            // This sends packets like CraftingDataPacket that were queued during configuration
            session.send_post_start_game_packets();

            // Send initial entity metadata to client
            // Ported from: JavaLoginTranslator.java line 112 - entity.updateBedrockMetadata()
            // This sends SetEntityDataPacket with the player's flags and metadata
            session.player_entity().update_bedrock_metadata(session);
        } else {
            // Player is already spawned - this is a server switch
            tracing::debug!("Server switch - player already spawned");

            session.skull_cache().write().clear(session);
            let current_bedrock_dimension = session.bedrock_dimension();

            // Check if we need an intermediate dimension switch to clear chunks
            let fake_dim = get_temporary_dimension(current_bedrock_dimension, new_bedrock_dimension);
            if fake_dim != new_bedrock_dimension {
                // The player's current dimension and new dimension are the same
                // We want a dimension switch to clear old chunks out, so switch to a
                // dimension that isn't the one we're currently in.
                // Another dimension switch will be required to switch back
                session.fast_switch_dimension(fake_dim);
            }

            // Nothing of the old server is here anymore
            session.remove_all_entities();

            // Remove all boss bars and re-add after dimension change
            // Boss bars need to be re-created after respawn/dimension change
            {
                let cache = session.boss_bar_cache();
                let uuids: Vec<uuid::Uuid> = cache.read().uuids();
                for uuid in &uuids {
                    if let Some(bar) = cache.read().get(uuid) {
                        bar.remove(session);
                    }
                }
            }
            // Boss bars will be re-added by update_all after respawn completes

            // Reset player entity attributes and metadata
            session.player_entity().reset_attributes();
            session.player_entity().base().reset_flags();

            // Clear open inventory
            session.set_current_inventory(None);

            // Send SetPlayerGameTypePacket
            // Convert to Bedrock game type: 0=Survival, 1=Creative, 2=Adventure, 6=Spectator
            let bedrock_game_type = match game_mode {
                0 => 0, // Survival
                1 => 1, // Creative
                2 => 2, // Adventure
                3 => 6, // Spectator (Bedrock uses 6 for spectator)
                _ => 0, // Default to Survival
            };
            let game_type_packet = SetPlayerGameTypePacket {
                game_type: bedrock_game_type,
            };
            session.send_packet(&game_type_packet);
        }

        // Send game rule for immediate respawn
        // Based on Java: packet.isEnableRespawnScreen()
        let game_rules_packet = GameRulesChangedPacket {
            game_rules: vec![GameRuleData {
                name: "doimmediaterespawn".to_string(),
                editable: false,
                value: GameRuleValue::Bool(!packet.enable_respawn_screen),
            }],
        };
        session.send_packet(&game_rules_packet);

        // Set reduced debug info
        session.set_reduced_debug_info(packet.reduced_debug_info);

        // Set server render distance AFTER connect() has sent StartGame
        // This sends ChunkRadiusUpdatedPacket which must come after StartGame
        session.set_server_render_distance(packet.view_distance);

        // Send Java client settings now that we know the server render distance
        session.send_java_client_settings();

        tracing::info!(
            "Player logged in: entity_id={}, game_mode={:?}, view_distance={}, dimension={}",
            packet.entity_id,
            packet.spawn_info.game_mode,
            packet.view_distance,
            packet.spawn_info.world_name
        );
    }
}
