//! Java login translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaLoginTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaLoginTranslator.java
//!
//! Handles the Login (Join Game) packet from the Java server.
//! This is the initial packet that tells the client they've joined the game.

use bedrockrs_proto::v786::enums::GameType;
use bedrockrs_proto::v786::packets::GameRulesChangedPacket;
use bedrockrs_proto::v786::types::{GameRuleChanged, GameRulesChangedPacketData, Type as GameRuleType};
use bedrockrs_proto::v786::GamePackets;

use geyserite_protocol_java::packets::clientbound::{ClientboundLoginPacket, GameMode};

use crate::entity::Entity;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java Login (Join Game) packets to Bedrock
///
/// This translator handles the initial login to a Java server,
/// setting up the player's state and sending the StartGamePacket to Bedrock.
pub struct JavaLoginTranslator;

impl PacketTranslator<ClientboundLoginPacket> for JavaLoginTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundLoginPacket) {
        tracing::debug!(
            "Received login packet: entity_id={}, hardcore={}, game_mode={:?}",
            packet.entity_id,
            packet.is_hardcore,
            packet.spawn_info.game_mode
        );

        // Set player entity ID on the player entity (via base())
        session.player_entity().base().set_entity_id(packet.entity_id);

        // Convert Java GameMode to our game mode value
        let game_mode = match packet.spawn_info.game_mode {
            GameMode::Survival => 0,
            GameMode::Creative => 1,
            GameMode::Adventure => 2,
            GameMode::Spectator => 3,
        };
        session.set_game_mode(game_mode);

        // Set server render distance
        session.set_server_render_distance(packet.view_distance);

        // Store dimension info
        // TODO: Store dimension type from spawn_info.dimension
        // TODO: Store world names from packet.world_names

        // Check if we need to send the spawn packet (first login vs server switch)
        let needs_spawn_packet = !session.sent_spawn_packet();

        if needs_spawn_packet {
            // The player has yet to spawn, so send the StartGame packet
            tracing::debug!("Sending StartGame packet (first login)");

            // Call connect() which will send StartGamePacket and other init packets
            session.connect();
        } else {
            // Player is already spawned - this is a server switch
            tracing::debug!("Server switch - player already spawned");

            // TODO: Handle server switch:
            // - Send dimension switch to clear chunks
            // - Remove all boss bars
            // - Reset entity attributes and metadata
            // - Clear inventories

            // Send SetPlayerGameTypePacket
            use bedrockrs_proto::v786::packets::SetPlayerGameTypePacket;
            let bedrock_game_type = match game_mode {
                0 => GameType::Survival,
                1 => GameType::Creative,
                2 => GameType::Adventure,
                3 => GameType::Spectator,
                _ => GameType::Survival,
            };
            let game_type_packet = SetPlayerGameTypePacket {
                player_game_type: bedrock_game_type,
            };
            session.queue_upstream_packet(GamePackets::SetPlayerGameType(game_type_packet));
        }

        // Send game rule for immediate respawn
        // Based on Java: packet.isEnableRespawnScreen()
        let game_rules_packet = GameRulesChangedPacket {
            rules_data: GameRulesChangedPacketData {
                rules_list: vec![GameRuleChanged {
                    rule_name: "doimmediaterespawn".to_string(),
                    can_be_modified_by_player: false,
                    rule_type: GameRuleType::Bool(!packet.enable_respawn_screen),
                }],
            },
        };
        session.queue_upstream_packet(GamePackets::GameRulesChanged(game_rules_packet));

        // Set reduced debug info
        session.set_reduced_debug_info(packet.reduced_debug_info);

        // Send Java client settings now that we know the server render distance
        session.send_java_client_settings();

        tracing::info!(
            "Player logged in: entity_id={}, game_mode={:?}, view_distance={}",
            packet.entity_id,
            packet.spawn_info.game_mode,
            packet.view_distance
        );

        // TODO: Handle plugin message channels (Floodgate, Erosion)
        // TODO: Handle dimension switching if needed
        // TODO: Call ChunkUtils::loadDimension
    }
}
