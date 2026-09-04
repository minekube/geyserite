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
use crate::translator::text::convert_message;
use crate::translator::PacketTranslator;

/// Translates Java system chat packets
///
/// System chat includes server messages, announcements, and action bar text.
/// These are different from player chat which has signatures.
///
/// Full implementation would handle:
/// - "chat.disabled.missingProfileKey" - secure chat warning (show localized Geyser message)
/// - "sleep.players_sleeping" - sleep progress (use LevelEventGenericPacket)
/// - "sleep.skipping_night" - night skipped (use LevelEventGenericPacket)
pub struct JavaSystemChatTranslator;

impl PacketTranslator<ClientboundSystemChatPacket> for JavaSystemChatTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSystemChatPacket) {
        let locale = session.locale();

        // Convert the JSON component message to Bedrock-compatible string
        let converted_message = convert_message(&packet.content, &locale);

        // Get XUID for the packet
        let xuid = session.xuid().unwrap_or_default();

        // Determine text packet type based on overlay flag
        let (text_type, message) = if packet.overlay {
            // Overlay/actionbar message - use JukeboxPopup with white color prefix
            // The white color ensures consistent display on action bar
            (TextType::JukeboxPopup, format!("§f{}", converted_message))
        } else {
            // Regular system message
            (TextType::System, converted_message)
        };

        let text_packet = TextPacket {
            text_type,
            needs_translation: false,
            source_name: String::new(),
            message: message.clone(),
            parameters: vec![],
            xuid,
            platform_chat_id: String::new(),
            filtered_message: String::new(),
        };

        log_system_chat_send(packet.overlay, message.len());

        // Queue or send based on spawn state
        // Full implementation would check session.sent_spawn_packet() and queue if not
        session.send_packet(&text_packet);
    }
}

/// System-chat content can still contain player identity; retain only safe metadata.
pub(crate) fn log_system_chat_send(overlay: bool, message_len: usize) {
    tracing::debug!(
        "Sending system chat to Bedrock (overlay={overlay}, message_len={message_len}, content=redacted)"
    );
}
