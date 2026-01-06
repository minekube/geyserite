//! Java set title text translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/title/JavaSetTitleTextTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/title/JavaSetTitleTextTranslator.java
//!
//! Handles title text display on the Bedrock client.

use bedrockrs_proto::v786::packets::{SetTitlePacket, TitleType};
use bedrockrs_proto::v786::GamePackets;
use geyserite_protocol_java::packets::clientbound::ClientboundSetTitleTextPacket;

use crate::session::GeyserSession;
use crate::translator::text::convert_message;
use crate::translator::PacketTranslator;

/// Translates Java title text packets
///
/// Sends a SetTitlePacket with Type.Title to the Bedrock client.
pub struct JavaSetTitleTextTranslator;

impl PacketTranslator<ClientboundSetTitleTextPacket> for JavaSetTitleTextTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetTitleTextPacket) {
        // Convert the message text
        let text = if packet.text.is_empty() {
            " ".to_string() // Space for empty text
        } else {
            convert_message(&packet.text, &session.locale())
        };

        let title_packet = SetTitlePacket {
            title_type: TitleType::Title,
            title_text: text.clone(),
            fade_in_time: 0,
            stay_time: 0,
            fade_out_time: 0,
            xuid: String::new(),
            platform_online_id: String::new(),
            filtered_title_text: text,
        };

        session.queue_upstream_packet(GamePackets::SetTitle(title_packet));
    }
}
