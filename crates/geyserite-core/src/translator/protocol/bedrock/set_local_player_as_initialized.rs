//! Bedrock set local player as initialized translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockSetLocalPlayerAsInitializedTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockSetLocalPlayerAsInitializedTranslator.java
//!
//! Handles the initialization signal from Bedrock clients. This is a critical packet
//! in the login sequence - it's sent when the Bedrock client has finished loading
//! the world and is ready to play.

use crate::geyser::Geyser;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use crate::util::login_encryption;
use geyserite_api::event::bedrock::SessionJoinEvent;
use geyserite_api::{AuthType, EventBus};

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

        // Handle authentication for online mode servers
        let geyser = Geyser::instance();
        let config = geyser.config();
        if config.remote.auth_type == AuthType::Online && !session.is_logged_in() {
            let bedrock_username = session.bedrock_username();

            // Check if this user is in the saved_user_logins list
            if config.saved_user_logins.contains(&bedrock_username) {
                // User is in saved logins - check if we have a cached auth chain
                if geyser.auth_chain_for(&bedrock_username).is_none() {
                    // No saved auth chain - show consent window to ask if user wants to save
                    login_encryption::build_and_show_consent_window(session);
                } else {
                    // We have a saved auth chain but it may have expired
                    // The token expiration form should have been cached earlier
                    session.resend_all_forms();
                }
            } else {
                // Not in saved logins - show the normal login window
                login_encryption::build_and_show_login_window(session);
            }
        }

        // Only proceed with rest if logged in to Java server
        if session.is_logged_in() {
            // Bedrock 1.18+ workaround - boss bars need refresh after init
            session.boss_bar_cache().update_all(session);

            // Another Bedrock 1.18+ workaround - pending inventories
            // When a container was opened during login, it needs to be re-opened after init
            crate::util::inventory_utils::open_pending_inventory(session);

            // Resend any queued forms (Bedrock 1.18+ workaround)
            session.resend_all_forms();

            // Send PlayerLoaded packet to Java server to complete login handshake
            session.send_player_loaded();

            if let Some(connection) = session.get_arc() {
                geyser.event_bus().fire(&mut SessionJoinEvent::new(Box::new(connection)));
            }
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
