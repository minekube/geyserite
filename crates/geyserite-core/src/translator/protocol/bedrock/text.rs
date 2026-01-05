//! Bedrock text packet translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockTextTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockTextTranslator.java
//!
//! Translates text packets from Bedrock clients into Java Edition chat messages
//! or commands.

use std::sync::Arc;

use bedrockrs_proto::v786::packets::TextPacket;
use bedrockrs_proto::v786::enums::TextPacketType;

use crate::session::GeyserSession;
use crate::translator::text::{convert_to_plain_text, is_too_long, normalize_space};
use crate::translator::PacketTranslator;

/// Translates Bedrock text packets to Java chat/commands
pub struct BedrockTextTranslator;

impl PacketTranslator<TextPacket> for BedrockTextTranslator {
    fn translate(&self, session: &GeyserSession, packet: TextPacket) {
        // Extract the message from the packet based on type
        let raw_message = match &packet.message_type {
            TextPacketType::Chat { message, .. } => message.clone(),
            TextPacketType::Raw(msg) => msg.clone(),
            TextPacketType::Whisper { message, .. } => message.clone(),
            TextPacketType::Announcement { message, .. } => message.clone(),
            TextPacketType::SystemMessage(msg) => msg.clone(),
            TextPacketType::Tip(msg) => msg.clone(),
            TextPacketType::Popup { message, .. } => message.clone(),
            TextPacketType::JukeboxPopup { message, .. } => message.clone(),
            TextPacketType::Translate { message, .. } => message.clone(),
            TextPacketType::TextObject(msg) => msg.clone(),
            TextPacketType::TextObjectWhisper(msg) => msg.clone(),
            TextPacketType::TextObjectAnnouncement(msg) => msg.clone(),
        };

        // Java trims all messages, and then checks for the leading slash
        let message = convert_to_plain_text(&normalize_space(&raw_message));

        if message.trim().is_empty() {
            // Java Edition just doesn't pass on empty messages
            return;
        }

        if message.starts_with('/') {
            // Commands start with a slash - strip it and send as command
            session.send_command(&message[1..]);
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
