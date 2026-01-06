//! Java disguised chat translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaDisguisedChatTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaDisguisedChatTranslator.java
//!
//! Handles disguised chat messages - system messages that look like player chat.

use bedrockrs_proto::v786::enums::TextPacketType;
use bedrockrs_proto::v786::packets::TextPacket;
use bedrockrs_proto::v786::GamePackets;

use geyserite_protocol_java::packets::clientbound::ClientboundDisguisedChatPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java disguised chat packets
///
/// Disguised chat messages appear like player chat but come from the server.
/// They include the sender name in the message formatting.
pub struct JavaDisguisedChatTranslator;

impl PacketTranslator<ClientboundDisguisedChatPacket> for JavaDisguisedChatTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundDisguisedChatPacket) {
        // Format the message with sender name
        // TODO: Properly handle chat type formatting based on chat_type ID
        let formatted_message = format!("<{}> {}", packet.sender_name, packet.message);

        let message_type = TextPacketType::Chat {
            player_name: packet.sender_name.clone(),
            message: formatted_message.clone(),
        };

        let xuid = session.xuid().unwrap_or_default();

        let text_packet = TextPacket {
            message_type,
            localize: false,
            sender_xuid: xuid,
            platform_id: String::new(),
            filtered_message: String::new(),
        };

        tracing::debug!(
            "Sending disguised chat to Bedrock: {}",
            &formatted_message[..formatted_message.len().min(50)]
        );

        if session.is_spawned() {
            session.queue_upstream_packet(GamePackets::Text(text_packet));
        } else {
            session.queue_post_start_game_packet(GamePackets::Text(text_packet));
        }
    }
}
