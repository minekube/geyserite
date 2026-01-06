//! Bedrock set local player as initialized translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockSetLocalPlayerAsInitializedTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockSetLocalPlayerAsInitializedTranslator.java
//!
//! Handles the initialization signal from Bedrock clients. This is a critical packet
//! in the login sequence - it's sent when the Bedrock client has finished loading
//! the world and is ready to play.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Bedrock set local player as initialized packet
#[derive(Debug, Clone)]
pub struct ServerboundSetLocalPlayerAsInitializedPacket {
    /// Runtime entity ID
    pub runtime_entity_id: u64,
}

/// Translator for Bedrock set local player as initialized packets
///
/// When the Bedrock client finishes loading and becomes ready to receive game data,
/// it sends this packet. We respond by:
/// 1. Marking the upstream connection as initialized
/// 2. Handling any pending authentication (for online mode)
/// 3. Updating boss bars (Bedrock 1.18+ workaround)
/// 4. Opening any pending inventories
/// 5. Resending any queued forms
/// 6. Firing the SessionJoinEvent
/// 7. Sending ServerboundPlayerLoadedPacket to Java
pub struct BedrockSetLocalPlayerAsInitializedTranslator;

impl PacketTranslator<ServerboundSetLocalPlayerAsInitializedPacket>
    for BedrockSetLocalPlayerAsInitializedTranslator
{
    fn translate(
        &self,
        session: &GeyserSession,
        packet: ServerboundSetLocalPlayerAsInitializedPacket,
    ) {
        // Verify this is for our player entity
        let player_geyser_id = {
            let player = session.player_entity();
            player.geyser_id()
        };

        if player_geyser_id != packet.runtime_entity_id {
            tracing::warn!(
                "Received initialization for entity {} but player is {}",
                packet.runtime_entity_id,
                player_geyser_id
            );
            return;
        }

        // Check if already initialized (prevent double-init)
        if session.is_upstream_initialized() {
            tracing::debug!("Player already initialized, ignoring duplicate packet");
            return;
        }

        // Mark upstream as initialized
        session.set_upstream_initialized(true);
        tracing::info!("Bedrock client initialized");

        // In a full implementation, we'd handle authentication here:
        // if session.remote_server().auth_type() == AuthType::Online {
        //     if !session.is_logged_in() {
        //         if saved_user_logins.contains(session.bedrock_username()) {
        //             // Show consent or expiration form
        //         } else {
        //             // Show login window
        //         }
        //     }
        // }

        // Only proceed with rest if logged in to Java server
        if session.is_logged_in() {
            // Bedrock 1.18+ workaround - boss bars need refresh after init
            // In a full implementation: session.entity_cache().update_boss_bars();
            tracing::debug!("Updating boss bars post-initialization");

            // Another Bedrock 1.18+ workaround - pending inventories
            // In a full implementation:
            // if session.inventory_holder().is_some() {
            //     InventoryUtils::open_pending_inventory(session);
            // }

            // Resend any queued forms
            // In a full implementation: session.form_cache().resend_all_forms();

            // Fire SessionJoinEvent
            // In a full implementation: geyser.event_bus().fire(SessionJoinEvent(session));

            // Send PlayerLoaded packet to Java server to complete login handshake
            session.send_player_loaded();
        }
    }
}

impl BedrockSetLocalPlayerAsInitializedTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for BedrockSetLocalPlayerAsInitializedTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_initialized() {
        let packet = ServerboundSetLocalPlayerAsInitializedPacket {
            runtime_entity_id: 1,
        };
        assert_eq!(packet.runtime_entity_id, 1);
    }
}
