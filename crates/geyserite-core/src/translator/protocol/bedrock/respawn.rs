//! Bedrock respawn translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockRespawnTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockRespawnTranslator.java
//!
//! Handles respawn packets from the Bedrock client when the player dies and
//! clicks the respawn button.

use bedrock_protocol_rs::packet::{RespawnPacket, RespawnState};

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Bedrock respawn packets
///
/// When the player dies and clicks respawn, Bedrock sends a RespawnPacket
/// with state CLIENT_READY. We forward this to the Java server.
pub struct BedrockRespawnTranslator;

impl PacketTranslator<RespawnPacket> for BedrockRespawnTranslator {
    fn translate(&self, session: &GeyserSession, packet: RespawnPacket) {
        if matches!(packet.state, RespawnState::ClientReady) {
            // Player clicked respawn after dying - send the respawn request to Java server
            session.send_respawn_request();
        }
    }
}
