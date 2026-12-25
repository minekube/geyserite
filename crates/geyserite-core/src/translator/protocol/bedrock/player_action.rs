//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/entity/player/BedrockPlayerActionTranslator.java

use bedrock_protocol_rs::packet::{
    EntityEventPacket, EntityEventType, PlayStatusPacket, PlayerActionPacket, PlayerActionType,
};
use geyserite_protocol_java::packets::serverbound::PlayerState;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

pub struct BedrockPlayerActionTranslator;

/// Most of the actions come with the player auth input now, only a few still use this packet.
impl PacketTranslator<PlayerActionPacket> for BedrockPlayerActionTranslator {
    fn translate(&self, session: &GeyserSession, packet: PlayerActionPacket) {
        let player = session.player_entity();
        match packet.action {
            // Both the server and the client are done with the respawn
            PlayerActionType::Respawn => {
                session.send_packet(&EntityEventPacket::new(
                    player.geyser_id(),
                    EntityEventType::Respawn,
                    0,
                ));
                // Otherwise players sometimes join and don't notice that they are dead
                player.send_attributes(session);
                // The client forgets it since 1.19.40
                player.update_bounding_box(session);
                // Needed to change the dimension since 1.19.81
                session.boss_bar_cache().read().update_all(session);
            }
            PlayerActionType::StopSleep => session.send_player_command(PlayerState::LeaveBed),
            PlayerActionType::DimensionChangeSuccess => {
                // Sometimes the client doesn't feel like loading
                session.send_packet(&PlayStatusPacket::player_spawn());
                player.send_attributes(session);
            }
            _ => {}
        }
    }
}
