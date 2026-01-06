//! Java set subtitle text translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/title/JavaSetSubtitleTextTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/title/JavaSetSubtitleTextTranslator.java
//!
//! Handles subtitle text display on the Bedrock client.

use bedrockrs_proto::v786::packets::{SetTitlePacket, TitleType};
use bedrockrs_proto::v786::GamePackets;
use geyserite_protocol_java::packets::clientbound::ClientboundSetSubtitleTextPacket;

use crate::session::GeyserSession;
use crate::translator::text::convert_message;
use crate::translator::PacketTranslator;

/// Translates Java subtitle text packets
///
/// Sends a SetTitlePacket with Type.Subtitle to the Bedrock client.
pub struct JavaSetSubtitleTextTranslator;

impl PacketTranslator<ClientboundSetSubtitleTextPacket> for JavaSetSubtitleTextTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetSubtitleTextPacket) {
        // Convert the message text
        let text = if packet.text.is_empty() {
            " ".to_string() // Space for empty text
        } else {
            convert_message(&packet.text, &session.locale())
        };

        let title_packet = SetTitlePacket {
            title_type: TitleType::Subtitle,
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
