//! Lets operators change the default game mode of the server in the settings of the client
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/entity/player/BedrockSetDefaultGameTypeTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/entity/player/BedrockSetDefaultGameTypeTranslator.java

use bedrock_protocol_rs::packet::{SetDefaultGameTypePacket, SetPlayerGameTypePacket};
use geyserite_protocol_java::packets::common::GameMode;

use crate::permissions::Permissions;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

pub struct BedrockSetDefaultGameTypeTranslator;

impl PacketTranslator<SetDefaultGameTypePacket> for BedrockSetDefaultGameTypeTranslator {
    fn translate(&self, session: &GeyserSession, packet: SetDefaultGameTypePacket) {
        if session.op_permission_level() >= 2 && session.has_permission(Permissions::SERVER_SETTINGS) {
            let name = format!("{:?}", GameMode::by_id(packet.game_type)).to_lowercase();
            session.send_command(&format!("defaultgamemode {name}"));
        }
        // A client with the default game mode changes its own one, too, without telling the server
        session.send_packet(&SetPlayerGameTypePacket::new(session.game_mode() as i32));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::translator::protocol::bedrock::set_difficulty::tests::sent_commands;

    #[tokio::test]
    async fn only_operators_with_the_permission_change_the_default_game_mode() {
        let session = GeyserSession::for_test().await;
        session.set_game_mode(1);
        let change = |game_type| {
            BedrockSetDefaultGameTypeTranslator.translate(&session, SetDefaultGameTypePacket::new(game_type));
            assert_eq!(session.take_sent::<SetPlayerGameTypePacket>()[0].game_type, 1);
            sent_commands(&session)
        };
        assert!(change(2).is_empty());

        session.set_op_permission_level(2);
        assert!(change(2).is_empty());
        session.permissions_for_test.lock().insert(Permissions::SERVER_SETTINGS);
        session.set_op_permission_level(1);
        assert!(change(2).is_empty());
        session.set_op_permission_level(2);
        assert_eq!(change(2), ["defaultgamemode adventure"]);
        assert_eq!(change(3), ["defaultgamemode spectator"]);
        assert_eq!(change(7), ["defaultgamemode survival"]);
    }
}
