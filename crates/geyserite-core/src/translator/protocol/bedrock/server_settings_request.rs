//! Shows the settings of Geyser in the settings screen of the client
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockServerSettingsRequestTranslator.java

use std::time::Duration;

use bedrock_protocol_rs::packet::{
    Difficulty as BedrockDifficulty, ServerSettingsRequestPacket, ServerSettingsResponsePacket,
    SetDifficultyPacket,
};

use crate::session::cache::Difficulty;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use crate::util::settings_utils;

pub struct BedrockServerSettingsRequestTranslator;

impl PacketTranslator<ServerSettingsRequestPacket> for BedrockServerSettingsRequestTranslator {
    fn translate(&self, session: &GeyserSession, _: ServerSettingsRequestPacket) {
        if !session.is_logged_in() {
            return;
        }

        // Players can always eat in peaceful worlds, which is why Bedrock usually doesn't know about them.
        // The settings screen should show the real difficulty, though.
        if session.world_cache().difficulty() == Difficulty::Peaceful {
            session.send_packet(&SetDifficultyPacket::new(BedrockDifficulty::Peaceful));
        }

        session.close_forms();
        let (id, form) = settings_utils::register_form(session);
        // Without the delay, the client doesn't show it: https://bugs.mojang.com/browse/MCPE-94012
        session.schedule_packet_delayed(Duration::from_secs(1), ServerSettingsResponsePacket::new(id, form));
    }
}
