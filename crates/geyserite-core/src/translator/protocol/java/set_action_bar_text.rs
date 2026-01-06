//! Java set action bar text translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/title/JavaSetActionBarTextTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/title/JavaSetActionBarTextTranslator.java
//!
//! Handles action bar text display on the Bedrock client.

use bedrockrs_proto::v786::packets::{SetTitlePacket, TitleType};
use bedrockrs_proto::v786::GamePackets;
use geyserite_protocol_java::packets::clientbound::ClientboundSetActionBarTextPacket;

use crate::session::GeyserSession;
use crate::translator::text::convert_message;
use crate::translator::PacketTranslator;

/// Translates Java action bar text packets
///
/// Sends a SetTitlePacket with Type.Actionbar to the Bedrock client.
pub struct JavaSetActionBarTextTranslator;

impl PacketTranslator<ClientboundSetActionBarTextPacket> for JavaSetActionBarTextTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetActionBarTextPacket) {
        // Convert the message text
        let text = if packet.text.is_empty() {
            " ".to_string() // Space for empty text
        } else {
            convert_message(&packet.text, &session.locale())
        };

        let title_packet = SetTitlePacket {
            title_type: TitleType::Actionbar,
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
