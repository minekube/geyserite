//! Java system chat translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaSystemChatTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaSystemChatTranslator.java
//!
//! Handles system chat messages from the Java server by sending a
//! TextPacket to the Bedrock client.

use bedrock_protocol_rs::packet::{TextPacket, TextType};
use geyserite_protocol_java::packets::clientbound::ClientboundSystemChatPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java system chat packets
///
/// System chat includes server messages, announcements, and action bar text.
/// These are different from player chat which has signatures.
pub struct JavaSystemChatTranslator;

impl PacketTranslator<ClientboundSystemChatPacket> for JavaSystemChatTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSystemChatPacket) {
        // TODO: Handle special translatable components like:
        // - "chat.disabled.missingProfileKey" - secure chat warning
        // - "sleep.players_sleeping" - sleep progress (use LevelEventGenericPacket)
        // - "sleep.skipping_night" - night skipped

        // Get XUID for the packet (empty for system messages)
        let xuid = session.xuid().unwrap_or_default();

        // Determine text packet type based on overlay flag
        let text_packet = if packet.overlay {
            // Overlay/actionbar message - use JukeboxPopup
            TextPacket {
                text_type: TextType::JukeboxPopup,
                needs_translation: false,
                source_name: String::new(),
                message: packet.content.clone(),
                parameters: vec![],
                xuid,
                platform_chat_id: String::new(),
                filtered_message: String::new(),
            }
        } else {
            // Regular system message
            TextPacket {
                text_type: TextType::System,
                needs_translation: false,
                source_name: String::new(),
                message: packet.content.clone(),
                parameters: vec![],
                xuid,
                platform_chat_id: String::new(),
                filtered_message: String::new(),
            }
        };

        tracing::debug!(
            "Sending system chat to Bedrock (overlay: {}): {}",
            packet.overlay,
            &packet.content[..packet.content.len().min(50)]
        );

        // Send packet directly using new bedrock-protocol-rs format
        // TODO: Handle post-start-game queueing for new packet format
        session.send_packet(&text_packet);
    }
}
