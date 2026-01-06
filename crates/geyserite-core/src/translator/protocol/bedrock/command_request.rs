//! Bedrock command request translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockCommandRequestTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockCommandRequestTranslator.java
//!
//! Translates command request packets from Bedrock clients into Java Edition commands.

use bedrockrs_proto::v786::packets::CommandRequestPacket;

use crate::session::GeyserSession;
use crate::translator::text::{convert_to_plain_text, normalize_space};
use crate::translator::PacketTranslator;

/// Translates Bedrock command requests to Java commands
pub struct BedrockCommandRequestTranslator;

impl PacketTranslator<CommandRequestPacket> for BedrockCommandRequestTranslator {
    fn translate(&self, session: &GeyserSession, packet: CommandRequestPacket) {
        // Convert to plain text and normalize whitespace
        let command = convert_to_plain_text(&packet.command);
        let normalized = normalize_space(&command);

        // Commands start with '/', strip it before sending
        if normalized.starts_with('/') {
            session.send_command(&normalized[1..]);
        } else {
            // Shouldn't happen but handle it anyway
            session.send_command(&normalized);
        }
    }
}
