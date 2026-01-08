//! Bedrock server settings request translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockServerSettingsRequestTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockServerSettingsRequestTranslator.java
//!
//! Handles server settings requests from Bedrock clients.
//! Opens the Geyser settings form when the player opens the server settings menu.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use crate::util::settings_utils;
use bedrock_protocol_rs::packet::{
    Difficulty, ServerSettingsRequestPacket, SetDifficultyPacket,
};

/// Bedrock server settings request packet (re-export for legacy compatibility)
#[derive(Debug, Clone)]
pub struct ServerboundServerSettingsRequestPacket;

/// Translator for Bedrock server settings request packets
pub struct BedrockServerSettingsRequestTranslator;

impl PacketTranslator<ServerSettingsRequestPacket> for BedrockServerSettingsRequestTranslator {
    fn translate(&self, session: &GeyserSession, _packet: ServerSettingsRequestPacket) {
        // UUID is null when we're not logged in, which causes permission checks to fail
        if !session.is_logged_in() {
            return;
        }

        // Peaceful difficulty allows always eating food - hence, we don't send it to Bedrock.
        // However, in order for server settings to show it properly, let's revert while in the menu!
        let world_difficulty = session.world_cache().difficulty();
        if matches!(world_difficulty, crate::session::cache::world_cache::Difficulty::Peaceful) {
            let set_difficulty_packet = SetDifficultyPacket::new(Difficulty::Peaceful);
            session.send_packet(&set_difficulty_packet);
        }

        // Build and send the settings form using SettingsUtils
        // This creates a CustomForm with:
        // - Show coordinates toggle (if allowed)
        // - Attack indicator dropdown (cooldown display preference)
        // - Custom skulls toggle (if enabled in config)
        // - Gamerule controls (if player has permission)
        settings_utils::build_and_send_form(session);

        tracing::debug!("Opening server settings form");
    }
}

impl BedrockServerSettingsRequestTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for BedrockServerSettingsRequestTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_request() {
        let _packet = ServerboundServerSettingsRequestPacket;
    }
}
