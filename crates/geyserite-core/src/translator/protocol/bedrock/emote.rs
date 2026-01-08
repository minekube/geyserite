//! Bedrock emote translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/entity/player/BedrockEmoteTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/entity/player/BedrockEmoteTranslator.java
//!
//! Handles emote playback from Bedrock clients.
//! Emotes are Bedrock-only - Java Edition has no equivalent.
//! This translator broadcasts emotes to other Bedrock players via SessionManager.

use bedrock_protocol_rs::packet::EmotePacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translator for Bedrock emote packets
pub struct BedrockEmoteTranslator;

impl PacketTranslator<EmotePacket> for BedrockEmoteTranslator {
    fn translate(&self, session: &GeyserSession, packet: EmotePacket) {
        // Emotes are Bedrock-only - Java Edition has no equivalent
        // The implementation broadcasts emotes to other Bedrock players

        // Note: Java Geyser fires ClientEmoteEvent allowing extensions to modify/cancel emotes.
        // The event is pre-cancelled if emotes are disabled in config. We check config directly
        // for now. Full event support requires: geyserite_api::ClientEmoteEvent with
        // Cancellable trait, then fire via event_bus before processing.
        // See: org.geysermc.geyser.api.event.bedrock.ClientEmoteEvent
        if !session.emotes_enabled() {
            tracing::trace!("Ignoring emote - emotes disabled in config");
            return;
        }

        // Get the player's Java entity ID for the broadcast
        let java_id = {
            let player = session.player_entity();
            player.base().entity_id()
        };
        let xuid = session.xuid().unwrap_or_default();
        let emote_id = packet.emote_id.clone();
        let emote_duration = packet.emote_duration;

        tracing::debug!(
            "Player {} (java_id={}) playing emote {} (duration: {})",
            packet.runtime_entity_id,
            java_id,
            emote_id,
            emote_duration
        );

        // Broadcast emote to all other Bedrock sessions via SessionManager
        session.broadcast_emote_to_others(java_id, &xuid, &emote_id, emote_duration as i32);
    }
}

impl BedrockEmoteTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for BedrockEmoteTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_emote_translator_exists() {
        let _translator = BedrockEmoteTranslator::new();
    }
}
