//! Java set health translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/player/JavaSetHealthTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/player/JavaSetHealthTranslator.java
//!
//! Handles health, hunger, and saturation updates for the player.

use bedrockrs_proto::v786::enums::PlayerRespawnState;
use bedrockrs_proto::v786::packets::update_attributes::AttributeData as BedrockAttributeData;
use bedrockrs_proto::v786::packets::{RespawnPacket, UpdateAttributesPacket};
use bedrockrs_proto::v786::types::ActorRuntimeID;
use bedrockrs_proto::v786::GamePackets;

use geyserite_protocol_java::packets::clientbound::ClientboundSetHealthPacket;

use crate::entity::player::AttributeType;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java set health packets
///
/// Updates the player's health, hunger, and saturation on the Bedrock client.
/// Also handles resurrection (coming back from death) with a respawn packet.
pub struct JavaSetHealthTranslator;

impl PacketTranslator<ClientboundSetHealthPacket> for JavaSetHealthTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetHealthPacket) {
        let player = session.player_entity();

        let old_health = player.health();

        // Check if player is being revived from death (e.g., totem of undying)
        if old_health <= 0.0 && packet.health.ceil() > 0.0 {
            // Needed as of 1.18.30 - when a player is revived from death,
            // we need to send a respawn packet to properly reset their state
            // This shouldn't trigger on a normal respawn because that sets health to 20
            let respawn_packet = RespawnPacket {
                position: player.base().position().to_vek(),
                state: PlayerRespawnState::ReadyToSpawn,
                player_runtime_id: ActorRuntimeID(player.geyser_id()),
            };
            session.queue_upstream_packet(GamePackets::Respawn(respawn_packet));
        }

        // Update player entity state
        player.set_health(packet.health);
        player.set_hunger(packet.food as f32);
        player.set_saturation(packet.saturation);

        // Build attribute list for Bedrock
        let mut attributes = Vec::new();

        // Health attribute
        let health_attr = player.create_health_attribute();
        attributes.push(create_bedrock_attribute(
            AttributeType::Health,
            health_attr.current,
            health_attr.min,
            health_attr.max,
        ));

        // Hunger attribute
        attributes.push(create_bedrock_attribute(
            AttributeType::Hunger,
            packet.food as f32,
            0.0,
            20.0,
        ));

        // Saturation attribute
        attributes.push(create_bedrock_attribute(
            AttributeType::Saturation,
            packet.saturation,
            0.0,
            20.0,
        ));

        let update_packet = UpdateAttributesPacket {
            target_runtime_id: ActorRuntimeID(player.geyser_id()),
            attribute_list: attributes,
            ticks_since_sim_started: 0,
        };

        tracing::debug!(
            "Sending health update: health={}, food={}, saturation={}",
            packet.health,
            packet.food,
            packet.saturation
        );

        if session.is_spawned() {
            session.queue_upstream_packet(GamePackets::UpdateAttributes(update_packet));
        } else {
            session.queue_post_start_game_packet(GamePackets::UpdateAttributes(update_packet));
        }
    }
}

/// Create a Bedrock attribute data structure
fn create_bedrock_attribute(
    attr_type: AttributeType,
    current: f32,
    min: f32,
    max: f32,
) -> BedrockAttributeData {
    let default = attr_type.default_value();
    BedrockAttributeData {
        min_value: min,
        max_value: max,
        current_value: current,
        default_min: min,
        default_max: max,
        default_value: default,
        attribute_name: attr_type.bedrock_name().to_string(),
        attribute_modifiers: Vec::new(),
    }
}
