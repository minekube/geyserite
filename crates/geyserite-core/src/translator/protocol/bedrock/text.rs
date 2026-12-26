//! Bedrock text packet translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockTextTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockTextTranslator.java
//!
//! Translates text packets from Bedrock clients into Java Edition chat messages
//! or commands.

use std::sync::Arc;

use bedrock_protocol_rs::packet::TextPacket;

use crate::session::GeyserSession;
use crate::translator::text::{convert_incoming_to_plain_text, is_too_long, normalize_space};
use crate::translator::PacketTranslator;

/// Translates Bedrock text packets to Java chat/commands
pub struct BedrockTextTranslator;

impl PacketTranslator<TextPacket> for BedrockTextTranslator {
    fn translate(&self, session: &GeyserSession, packet: TextPacket) {
        // Extract the message from the packet - the new TextPacket has a flat structure
        let raw_message = packet.message.clone();

        // Java trims all messages, and then checks for the leading slash
        let message = convert_incoming_to_plain_text(&normalize_space(&raw_message));

        if message.trim().is_empty() {
            // Java Edition just doesn't pass on empty messages
            return;
        }

        // Commands start with a slash - strip it and send as command
        if let Some(command) = message.strip_prefix('/') {
            session.send_command(command);
            return;
        }

        if is_too_long(&message, session) {
            return;
        }

        session.send_chat(&message);
    }
}

/// Create a new BedrockTextTranslator instance
pub fn create() -> Arc<BedrockTextTranslator> {
    Arc::new(BedrockTextTranslator)
}
