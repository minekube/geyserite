//! Bedrock show credits translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockShowCreditsTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockShowCreditsTranslator.java
//!
//! Handles when the player finishes watching the end credits.

use bedrockrs_proto::v786::packets::{CreditsState, ShowCreditsPacket};

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Bedrock show credits packets
///
/// When the player finishes watching the end credits (after defeating the Ender Dragon),
/// this translator sends a respawn request to the Java server.
pub struct BedrockShowCreditsTranslator;

impl PacketTranslator<ShowCreditsPacket> for BedrockShowCreditsTranslator {
    fn translate(&self, session: &GeyserSession, packet: ShowCreditsPacket) {
        if matches!(packet.credits_state, CreditsState::Finished) {
            // When player finishes watching credits after defeating Ender Dragon,
            // send respawn request to teleport them back to the overworld
            session.send_respawn_request();
        }
    }
}
