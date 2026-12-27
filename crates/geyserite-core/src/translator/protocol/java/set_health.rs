//! Java set health translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/player/JavaSetHealthTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/player/JavaSetHealthTranslator.java
//!
//! Handles health, hunger, and saturation updates for the player.

use bedrock_protocol_rs::packet::{RespawnPacket, RespawnState};

use geyserite_protocol_java::packets::clientbound::ClientboundSetHealthPacket;

use crate::entity::GeyserAttributeType;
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
                position: player.bedrock_position(session).into(),
                state: RespawnState::ServerReady,
                runtime_entity_id: 0,
            };
            session.send_packet(&respawn_packet);
        }

        player.set_health(packet.health);
        let attributes: Vec<_> = [
            Some(player.remember_health()),
            player.remember_value(GeyserAttributeType::Hunger, packet.food as f32),
            player.remember_value(GeyserAttributeType::Saturation, packet.saturation),
        ]
        .into_iter()
        .flatten()
        .collect();

        tracing::debug!(
            "Sending health update: health={}, food={}, saturation={}",
            packet.health,
            packet.food,
            packet.saturation
        );

        player.send_attributes(session, &attributes);
    }
}
