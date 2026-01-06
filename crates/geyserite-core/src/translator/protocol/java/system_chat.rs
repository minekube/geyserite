//! Java system chat translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaSystemChatTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaSystemChatTranslator.java
//!
//! Handles system chat messages from the Java server by sending a
//! TextPacket to the Bedrock client.

use bedrockrs_proto::v786::enums::TextPacketType;
use bedrockrs_proto::v786::packets::TextPacket;
use bedrockrs_proto::v786::GamePackets;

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

        // Determine text packet type based on overlay flag
        let message_type = if packet.overlay {
            // Overlay/actionbar message
            TextPacketType::JukeboxPopup {
                message: packet.content.clone(),
                parameter_list: vec![],
            }
        } else {
            // Regular system message
            TextPacketType::SystemMessage(packet.content.clone())
        };

        // Get XUID for the packet (empty for system messages)
        let xuid = session.xuid().unwrap_or_default();

        let text_packet = TextPacket {
            message_type,
            localize: false,
            sender_xuid: xuid,
            platform_id: String::new(),
            filtered_message: String::new(),
        };

        tracing::debug!(
            "Sending system chat to Bedrock (overlay: {}): {}",
            packet.overlay,
            &packet.content[..packet.content.len().min(50)]
        );

        // Queue packet - if not spawned yet, it will be queued for after spawn
        if session.is_spawned() {
            session.queue_upstream_packet(GamePackets::Text(text_packet));
        } else {
            session.queue_post_start_game_packet(GamePackets::Text(text_packet));
        }
    }
}
