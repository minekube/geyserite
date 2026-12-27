//! Bedrock show credits translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockShowCreditsTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockShowCreditsTranslator.java
//!
//! Handles when the player finishes watching the end credits.

use bedrock_protocol_rs::packet::{CreditsStatus, ShowCreditsPacket};

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Bedrock show credits packets
///
/// When the player finishes watching the end credits (after defeating the Ender Dragon),
/// this translator sends a respawn request to the Java server.
pub struct BedrockShowCreditsTranslator;

impl PacketTranslator<ShowCreditsPacket> for BedrockShowCreditsTranslator {
    fn translate(&self, session: &GeyserSession, packet: ShowCreditsPacket) {
        if matches!(packet.status, CreditsStatus::EndCredits) {
            // When player finishes watching credits after defeating Ender Dragon,
            // send respawn request to teleport them back to the overworld
            session.send_respawn_request();
        }
    }
}

#[cfg(test)]
mod tests {
    use bedrock_protocol_rs::packet::CreditsStatus::{EndCredits, StartCredits};
    use geyserite_protocol_java::packets::clientbound::ClientboundGameEventPacket;
    use geyserite_protocol_java::packets::serverbound::ServerboundClientCommandPacket;

    use super::*;
    use crate::translator::protocol::bedrock::player_auth_input::tests::standing_player;
    use crate::translator::protocol::java::game_event::JavaGameEventTranslator;

    const WIN_GAME: u8 = 4;

    #[tokio::test]
    async fn the_player_goes_home_when_they_saw_the_credits() {
        let session = standing_player().await;
        let respawns = || {
            let sent = std::mem::take(&mut *session.sent_java_packets.lock());
            // 0 is the respawn
            sent.iter().filter(|(id, data)| *id == ServerboundClientCommandPacket::PACKET_ID && data[..] == [0]).count()
        };
        let win =
            |value| JavaGameEventTranslator.translate(&session, ClientboundGameEventPacket { event: WIN_GAME, value });
        respawns();

        win(1.0);
        let credits = session.take_sent::<ShowCreditsPacket>();
        assert_eq!(credits.len(), 1);
        assert_eq!(credits[0].status, StartCredits);
        let runtime_entity_id = session.player_entity().geyser_id();
        assert_eq!(credits[0].runtime_entity_id, runtime_entity_id);
        assert_eq!(respawns(), 0);

        BedrockShowCreditsTranslator.translate(&session, ShowCreditsPacket { runtime_entity_id, status: StartCredits });
        assert_eq!(respawns(), 0);
        BedrockShowCreditsTranslator.translate(&session, ShowCreditsPacket { runtime_entity_id, status: EndCredits });
        assert_eq!(respawns(), 1);

        // They know them already
        win(0.0);
        assert!(session.take_sent::<ShowCreditsPacket>().is_empty());
        assert_eq!(respawns(), 1);
    }
}
