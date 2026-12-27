//! Java set experience translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/player/JavaSetExperienceTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/player/JavaSetExperienceTranslator.java
//!
//! Handles experience bar and level updates for the player.

use geyserite_protocol_java::packets::clientbound::ClientboundSetExperiencePacket;

use crate::entity::GeyserAttributeType;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java set experience packets
///
/// Updates the player's experience bar and level on the Bedrock client.
pub struct JavaSetExperienceTranslator;

impl PacketTranslator<ClientboundSetExperiencePacket> for JavaSetExperienceTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetExperiencePacket) {
        let player = session.player_entity();

        let attributes: Vec<_> = [
            player.remember_value(GeyserAttributeType::Experience, packet.experience_bar),
            player.remember_value(GeyserAttributeType::ExperienceLevel, packet.experience_level as f32),
        ]
        .into_iter()
        .flatten()
        .collect();

        tracing::debug!(
            "Sending experience update: bar={}, level={}, total={}",
            packet.experience_bar,
            packet.experience_level,
            packet.total_experience
        );

        player.send_attributes(session, &attributes);
    }
}
