//! Java set experience translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/player/JavaSetExperienceTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/player/JavaSetExperienceTranslator.java
//!
//! Handles experience bar and level updates for the player.

use bedrockrs_proto::v786::packets::update_attributes::AttributeData as BedrockAttributeData;
use bedrockrs_proto::v786::packets::UpdateAttributesPacket;
use bedrockrs_proto::v786::types::ActorRuntimeID;
use bedrockrs_proto::v786::GamePackets;

use geyserite_protocol_java::packets::clientbound::ClientboundSetExperiencePacket;

use crate::entity::player::AttributeType;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java set experience packets
///
/// Updates the player's experience bar and level on the Bedrock client.
pub struct JavaSetExperienceTranslator;

impl PacketTranslator<ClientboundSetExperiencePacket> for JavaSetExperienceTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetExperiencePacket) {
        let player = session.player_entity();

        // Update player entity state
        player.set_experience_progress(packet.experience_bar);
        player.set_experience_level(packet.experience_level);
        player.set_total_experience(packet.total_experience);

        // Build attribute list for Bedrock
        let mut attributes = Vec::new();

        // Experience progress (0.0-1.0)
        attributes.push(BedrockAttributeData {
            min_value: 0.0,
            max_value: 1.0,
            current_value: packet.experience_bar,
            default_min: 0.0,
            default_max: 1.0,
            default_value: 0.0,
            attribute_name: AttributeType::Experience.bedrock_name().to_string(),
            attribute_modifiers: Vec::new(),
        });

        // Experience level (0-24791)
        attributes.push(BedrockAttributeData {
            min_value: 0.0,
            max_value: 24791.0,
            current_value: packet.experience_level as f32,
            default_min: 0.0,
            default_max: 24791.0,
            default_value: 0.0,
            attribute_name: AttributeType::ExperienceLevel.bedrock_name().to_string(),
            attribute_modifiers: Vec::new(),
        });

        let update_packet = UpdateAttributesPacket {
            target_runtime_id: ActorRuntimeID(player.geyser_id()),
            attribute_list: attributes,
            ticks_since_sim_started: 0,
        };

        tracing::debug!(
            "Sending experience update: bar={}, level={}, total={}",
            packet.experience_bar,
            packet.experience_level,
            packet.total_experience
        );

        if session.is_spawned() {
            session.queue_upstream_packet(GamePackets::UpdateAttributes(update_packet));
        } else {
            session.queue_post_start_game_packet(GamePackets::UpdateAttributes(update_packet));
        }
    }
}
