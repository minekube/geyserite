//! Lets operators change the difficulty in the settings of the client
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/entity/player/BedrockSetDifficultyTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/entity/player/BedrockSetDifficultyTranslator.java

use bedrock_protocol_rs::packet::SetDifficultyPacket;

use crate::permissions::Permissions;
use crate::session::cache::Difficulty;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

pub struct BedrockSetDifficultyTranslator;

impl PacketTranslator<SetDifficultyPacket> for BedrockSetDifficultyTranslator {
    fn translate(&self, session: &GeyserSession, packet: SetDifficultyPacket) {
        let difficulty = packet.difficulty as i32;
        if may_change_settings(session) && difficulty != session.world_cache().difficulty().to_id() {
            // Java starts from the first one again after the last one
            let name = format!("{:?}", Difficulty::from_id(difficulty.rem_euclid(4))).to_lowercase();
            session.send_command(&format!("difficulty {name}"));
        }
    }
}

/// The client only asks if the player is an operator, but Geyser has a permission for it, too
pub(super) fn may_change_settings(session: &GeyserSession) -> bool {
    session.op_permission_level() >= 2 && session.has_permission(Permissions::SERVER_SETTINGS)
}

#[cfg(test)]
pub(super) mod tests {
    use geyserite_protocol_java::packets::serverbound::ServerboundChatCommandSignedPacket;
    use geyserite_protocol_java::MinecraftPacket;

    use super::*;

    /// The commands that the server got since the last call
    pub fn sent_commands(session: &GeyserSession) -> Vec<String> {
        std::mem::take(&mut *session.sent_java_packets.lock())
            .into_iter()
            .map(|(_, mut data)| ServerboundChatCommandSignedPacket::deserialize(&mut data).unwrap().command)
            .collect()
    }

    #[tokio::test]
    async fn only_operators_with_the_permission_change_the_difficulty() {
        let session = GeyserSession::for_test().await;
        session.world_cache().set_difficulty(Difficulty::Normal);
        let change = |difficulty| {
            BedrockSetDifficultyTranslator.translate(&session, SetDifficultyPacket { difficulty });
            sent_commands(&session)
        };
        assert!(change(3).is_empty());

        session.set_op_permission_level(2);
        assert!(change(3).is_empty());

        session.test_permissions.lock().push(Permissions::SERVER_SETTINGS);
        assert_eq!(change(3), ["difficulty hard"]);
        assert_eq!(change(4), ["difficulty peaceful"]);
        assert!(change(2).is_empty());
    }
}
