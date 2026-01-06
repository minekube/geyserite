//! Java change difficulty translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaChangeDifficultyTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaChangeDifficultyTranslator.java
//!
//! Handles difficulty changes from the Java server by sending a
//! SetDifficultyPacket to the Bedrock client.

use bedrockrs_proto::v786::enums::Difficulty;
use bedrockrs_proto::v786::packets::SetDifficultyPacket;
use bedrockrs_proto::v786::GamePackets;

use geyserite_protocol_java::packets::clientbound::ClientboundChangeDifficultyPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java difficulty change packets
///
/// Converts the Java difficulty level to Bedrock format and sends
/// a SetDifficultyPacket to the Bedrock client.
pub struct JavaChangeDifficultyTranslator;

impl PacketTranslator<ClientboundChangeDifficultyPacket> for JavaChangeDifficultyTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundChangeDifficultyPacket) {
        // TODO: Store difficulty in world cache
        // session.world_cache().set_difficulty(packet.difficulty);

        // Convert Java difficulty to Bedrock difficulty
        // Java: 0=peaceful, 1=easy, 2=normal, 3=hard
        // Bedrock: same mapping
        //
        // Note: In Java Geyser, peaceful difficulty is converted to easy
        // to allow eating food (Bedrock peaceful doesn't have hunger)
        let bedrock_difficulty = if packet.difficulty == 0 {
            Difficulty::Easy // Convert peaceful to easy
        } else {
            match packet.difficulty {
                1 => Difficulty::Easy,
                2 => Difficulty::Normal,
                3 => Difficulty::Hard,
                _ => Difficulty::Normal,
            }
        };

        tracing::debug!(
            "Sending difficulty change to Bedrock: {:?} (Java: {})",
            bedrock_difficulty,
            packet.difficulty
        );

        let set_difficulty = SetDifficultyPacket {
            difficulty: bedrock_difficulty,
        };

        // Queue the packet to be sent to the Bedrock client
        session.queue_upstream_packet(GamePackets::SetDifficulty(set_difficulty));
    }
}
