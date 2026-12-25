//! Bedrock server settings request translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockServerSettingsRequestTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockServerSettingsRequestTranslator.java
//!
//! Handles server settings requests from Bedrock clients.
//! Opens the Geyser settings form when the player opens the server settings menu.

use std::time::Duration;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use crate::util::settings_utils;
use bedrock_protocol_rs::packet::{
    Difficulty, ServerSettingsRequestPacket, ServerSettingsResponsePacket, SetDifficultyPacket,
};

/// Fixes https://bugs.mojang.com/browse/MCPE-94012 because of the delay.
/// Matches Java's `BedrockServerSettingsRequestTranslator`, which schedules
/// the `ServerSettingsResponsePacket` 1 second after building the form.
const SERVER_SETTINGS_RESPONSE_DELAY: Duration = Duration::from_secs(1);

/// Bedrock server settings request packet (re-export for legacy compatibility)
#[derive(Debug, Clone)]
pub struct ServerboundServerSettingsRequestPacket;

/// Translator for Bedrock server settings request packets
pub struct BedrockServerSettingsRequestTranslator;

impl PacketTranslator<ServerSettingsRequestPacket> for BedrockServerSettingsRequestTranslator {
    fn translate(&self, session: &GeyserSession, _: ServerSettingsRequestPacket) {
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

        // The Bedrock settings menu replaces any currently open form.
        session.close_forms();

        // Build the settings form using SettingsUtils and register it in the
        // form cache, but (unlike the `/settings` command) don't send it via
        // ModalFormRequestPacket - the Bedrock "Server Settings" menu expects
        // a ServerSettingsResponsePacket instead, sent after a 1 second delay
        // to work around MCPE-94012.
        let (form_id, form_data) = settings_utils::build_form_and_register(session);
        session.schedule_in_event_loop(SERVER_SETTINGS_RESPONSE_DELAY, move |session| {
            session.send_packet(&ServerSettingsResponsePacket::new(form_id, form_data));
        });

        tracing::debug!("Opening server settings form (form_id={})", form_id);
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
