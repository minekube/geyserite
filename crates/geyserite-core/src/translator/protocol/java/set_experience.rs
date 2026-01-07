//! Java set experience translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/player/JavaSetExperienceTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/player/JavaSetExperienceTranslator.java
//!
//! Handles experience bar and level updates for the player.

use bedrock_protocol_rs::packet::{AttributeData, UpdateAttributesPacket};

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
        attributes.push(AttributeData {
            name: AttributeType::Experience.bedrock_name().to_string(),
            minimum: 0.0,
            maximum: 1.0,
            value: packet.experience_bar,
            default_minimum: 0.0,
            default_maximum: 1.0,
            default_value: 0.0,
            modifiers: Vec::new(),
        });

        // Experience level (0-24791)
        attributes.push(AttributeData {
            name: AttributeType::ExperienceLevel.bedrock_name().to_string(),
            minimum: 0.0,
            maximum: 24791.0,
            value: packet.experience_level as f32,
            default_minimum: 0.0,
            default_maximum: 24791.0,
            default_value: 0.0,
            modifiers: Vec::new(),
        });

        let update_packet = UpdateAttributesPacket {
            runtime_entity_id: player.geyser_id(),
            attributes,
            tick: 0,
        };

        tracing::debug!(
            "Sending experience update: bar={}, level={}, total={}",
            packet.experience_bar,
            packet.experience_level,
            packet.total_experience
        );

        session.send_packet(&update_packet);
    }
}
