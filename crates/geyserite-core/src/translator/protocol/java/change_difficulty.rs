//! Java change difficulty translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaChangeDifficultyTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaChangeDifficultyTranslator.java
//!
//! Handles difficulty changes from the Java server by sending a
//! SetDifficultyPacket to the Bedrock client.

use bedrock_protocol_rs::packet::SetDifficultyPacket;

use geyserite_protocol_java::packets::clientbound::ClientboundChangeDifficultyPacket;

use crate::session::cache::Difficulty;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java difficulty change packets
///
/// Converts the Java difficulty level to Bedrock format and sends
/// a SetDifficultyPacket to the Bedrock client.
pub struct JavaChangeDifficultyTranslator;

impl PacketTranslator<ClientboundChangeDifficultyPacket> for JavaChangeDifficultyTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundChangeDifficultyPacket) {
        let difficulty = Difficulty::from_id(packet.difficulty as i32);
        session.world_cache().set_difficulty(difficulty);

        // Peaceful difficulty allows always eating food, so the client doesn't get to know it
        let shown = if difficulty == Difficulty::Peaceful { Difficulty::Easy } else { difficulty };
        session.send_packet(&SetDifficultyPacket { difficulty: shown.to_id() });
    }
}
