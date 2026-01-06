//! Java set title translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/title/JavaSetTitleTextTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/title/JavaSetTitleTextTranslator.java
//!
//! Handles title text from the Java server by sending a SetTitlePacket
//! to the Bedrock client.

use bedrockrs_proto::v786::packets::{SetTitlePacket, TitleType};
use bedrockrs_proto::v786::GamePackets;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// A simple title packet struct for this translator
/// We define our own since there's no Java packet type defined yet
pub struct TitlePacket {
    pub title_type: TitleKind,
    pub text: String,
}

/// Kind of title to display
pub enum TitleKind {
    Title,
    Subtitle,
    Actionbar,
    Clear,
    Reset,
    Times { fade_in: i32, stay: i32, fade_out: i32 },
}

/// Translates Java title packets
///
/// Converts Java title text to Bedrock SetTitlePacket format.
pub struct JavaSetTitleTranslator;

impl JavaSetTitleTranslator {
    /// Send a title to the Bedrock client
    pub fn send_title(session: &GeyserSession, title_type: TitleKind, text: String) {
        let (bedrock_type, fade_in, stay, fade_out) = match title_type {
            TitleKind::Title => (TitleType::Title, 0, 0, 0),
            TitleKind::Subtitle => (TitleType::Subtitle, 0, 0, 0),
            TitleKind::Actionbar => (TitleType::Actionbar, 0, 0, 0),
            TitleKind::Clear => (TitleType::Clear, 0, 0, 0),
            TitleKind::Reset => (TitleType::Reset, 0, 0, 0),
            TitleKind::Times { fade_in, stay, fade_out } => (TitleType::Times, fade_in, stay, fade_out),
        };

        // Handle empty text (space is used as a workaround for truly empty titles)
        let title_text = if text.is_empty() { " ".to_string() } else { text };

        let set_title_packet = SetTitlePacket {
            title_type: bedrock_type,
            title_text: title_text.clone(),
            fade_in_time: fade_in,
            stay_time: stay,
            fade_out_time: fade_out,
            xuid: String::new(),
            platform_online_id: String::new(),
            filtered_title_text: title_text,
        };

        tracing::debug!("Sending title: {:?}", set_title_packet.title_type);

        session.queue_upstream_packet(GamePackets::SetTitle(set_title_packet));
    }
}

impl PacketTranslator<TitlePacket> for JavaSetTitleTranslator {
    fn translate(&self, session: &GeyserSession, packet: TitlePacket) {
        Self::send_title(session, packet.title_type, packet.text);
    }
}
