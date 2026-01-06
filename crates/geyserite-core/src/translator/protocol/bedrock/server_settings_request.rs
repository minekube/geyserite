//! Bedrock server settings request translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockServerSettingsRequestTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockServerSettingsRequestTranslator.java
//!
//! Handles server settings requests from Bedrock clients.
//! Opens the Geyser settings form when the player opens the server settings menu.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use bedrockrs_proto::v786::enums::Difficulty;
use bedrockrs_proto::v786::packets::ServerSettingsRequestPacket;
use bedrockrs_proto::v786::packets::ServerSettingsResponsePacket;
use bedrockrs_proto::v786::packets::SetDifficultyPacket;
use bedrockrs_proto::v786::GamePackets;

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
            let set_difficulty_packet = SetDifficultyPacket {
                difficulty: Difficulty::Peaceful,
            };
            session.queue_upstream_packet(GamePackets::SetDifficulty(set_difficulty_packet));
        }

        // Build the settings form
        // In a full implementation, this would:
        // 1. Build a CustomForm with settings sliders (render distance, etc.)
        // 2. Add form to the form cache to track responses
        // 3. Serialize form to JSON
        //
        // For now, we send a basic form structure
        let form_id = session.next_form_id();
        let form_json = build_settings_form();

        // Schedule the response with 1 second delay to fix MCPE-94012 bug
        // In Geyser: session.scheduleInEventLoop(() -> { ... }, 1, TimeUnit.SECONDS);
        //
        // For now, send immediately (TODO: add delay scheduling)
        let response_packet = ServerSettingsResponsePacket {
            form_id,
            form_ui_json: form_json,
        };
        session.queue_upstream_packet(GamePackets::ServerSettingsResponse(response_packet));

        tracing::debug!("Sent server settings form (form_id={})", form_id);
    }
}

/// Build the settings form JSON
///
/// This creates a CustomForm with Geyser settings.
fn build_settings_form() -> String {
    // Basic form structure - in a full implementation this would be built by SettingsUtils
    // with settings like render distance, show coordinates, etc.

    // Custom form JSON structure for Bedrock
    serde_json::json!({
        "type": "custom_form",
        "title": "Geyser Settings",
        "content": [
            {
                "type": "label",
                "text": "Configure your Geyser settings"
            },
            {
                "type": "slider",
                "text": "Render Distance",
                "min": 1,
                "max": 32,
                "step": 1,
                "default": 8
            }
        ]
    })
    .to_string()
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
