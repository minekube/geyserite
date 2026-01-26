//! Java finish configuration translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaFinishConfigurationTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaFinishConfigurationTranslator.java
//!
//! Handles the transition from configuration phase to play phase.
//! This involves clearing player lists, sending crafting data, and resetting scoreboards.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Java finish configuration packet
///
/// Sent when the server finishes the configuration phase and is ready
/// to transition to the play phase.
#[derive(Debug, Clone)]
pub struct ClientboundFinishConfigurationPacket;

/// Translator for Java finish configuration packets
pub struct JavaFinishConfigurationTranslator;

impl PacketTranslator<ClientboundFinishConfigurationPacket> for JavaFinishConfigurationTranslator {
    fn translate(&self, session: &GeyserSession, _packet: ClientboundFinishConfigurationPacket) {
        use bedrock_protocol_rs::packet::{CraftingDataPacket, PlayerListPacket};
        use geyserite_protocol_java::packet::RawPacket;
        use geyserite_protocol_java::packets::serverbound::ServerboundFinishConfigurationPacket;
        use bytes::BytesMut;

        tracing::info!("[CONFIG] Received FinishConfiguration from Java server");

        // NOTE: ClientInformation is sent later via send_java_client_settings() in login.rs
        // after we receive the Login packet and know the server's render distance.
        // We don't send it here to avoid race conditions with state transitions.

        // Send the acknowledgement packet to the Java server
        // This is required to transition from Configuration to Game state
        {
            let downstream = session.downstream().read();
            if let Some(ref ds) = *downstream {
                let client = ds.client();
                let ack = ServerboundFinishConfigurationPacket::new();
                let mut buf = BytesMut::new();
                ack.encode(&mut buf);
                let raw = RawPacket::new(ServerboundFinishConfigurationPacket::PACKET_ID, buf.freeze());

                tracing::debug!(
                    "[JAVA -> SERVER] Packet ID={} (0x{:02X}) Name=FinishConfiguration State=Configuration DataLen=0",
                    ServerboundFinishConfigurationPacket::PACKET_ID, ServerboundFinishConfigurationPacket::PACKET_ID
                );

                // Update atomic state immediately for lock-free reads
                ds.set_state_sync(geyserite_protocol_java::ProtocolState::Game);

                tokio::spawn({
                    let client = client.clone();
                    async move {
                        let mut client_guard = client.lock().await;
                        if client_guard.is_connected() {
                            // Send the ack and transition to Game state
                            if let Err(e) = client_guard.send_raw(&raw).await {
                                tracing::error!("Failed to send FinishConfiguration ack: {}", e);
                            } else {
                                // Transition to Game state on the client
                                client_guard.set_state(geyserite_protocol_java::ProtocolState::Game);
                                tracing::info!("[JAVA] State transition: Configuration -> Game");
                            }
                        }
                    }
                });
            }
        }

        // Mark the session as logged in (this triggers StartGame packet in the handler loop)
        session.set_logged_in(true);

        // Clear the player list, as on Java the player list is cleared
        // after transitioning from config to play phase
        // First collect tab list UUIDs, then send remove packet, then clear cache
        let tab_list_uuids: Vec<uuid::Uuid> = {
            let entity_cache = session.entity_cache().read();
            entity_cache.all_player_entities()
                .iter()
                .map(|p| p.tab_list_uuid())
                .collect()
        };

        // Send PlayerListPacket with REMOVE action for all players
        if !tab_list_uuids.is_empty() {
            let packet = PlayerListPacket::remove(tab_list_uuids);
            session.send_packet(&packet);
        }

        // Now clear the player entities from cache
        session.entity_cache().write().clear_player_entities();

        // Queue CraftingDataPacket to clear old recipes
        // Full recipe translation happens in update_recipes.rs when recipes are received
        // IMPORTANT: This must be queued, not sent immediately, because the client
        // must receive StartGame first. See Java's JavaFinishConfigurationTranslator
        // which calls queuePostStartGamePacket() instead of sendUpstreamPacket().
        let crafting_packet = CraftingDataPacket::with_clean(true);
        session.queue_post_start_game_packet(&crafting_packet);

        // Reset the scoreboard since configuration phase removes it
        session.scoreboard().reset();

        tracing::debug!("[CONFIG] Finished configuration phase, session marked as logged in");
    }
}

impl JavaFinishConfigurationTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaFinishConfigurationTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_creation() {
        let _packet = ClientboundFinishConfigurationPacket;
    }
}
