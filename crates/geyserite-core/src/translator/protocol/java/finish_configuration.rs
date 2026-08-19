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
                            if let Err(e) = client_guard.send_raw(&raw) {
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
        // `queue_post_start_game_packet` already sends immediately instead of queueing once
        // StartGame has been sent (see its doc), matching Java's
        // `if (session.isSentSpawnPacket()) { sendPacket(...) } else { queuePostStartGamePacket(...) }`.
        //
        // TODO: Java also adds `CARTOGRAPHY_RECIPES` (4 `MultiRecipeData` UUIDs required to
        // unlock the Bedrock cartography table's map-extending/cloning/upgrading/locking UI)
        // and `Registries.POTION_MIXES.forVersion(...)` to this packet
        // (JavaFinishConfigurationTranslator / JavaUpdateRecipesTranslator, both currently
        // unported here - `POTION_MIXES` registry data already exists in
        // `registry/loader/potion_mix_registry_loader.rs` but nothing sends it, and
        // `bedrock_protocol_rs::packet::CraftingDataPacket::potion_mix_data` /
        // `CraftingDataType::Multi` are never populated). This is a pre-existing gap that
        // predates upstream commit ba8eabb91 - not introduced by it - so cartography-table
        // crafting and brewing-stand potion mixing are currently non-functional for Bedrock
        // players. Tracked separately; out of scope for the ba8eabb91 recipe-duplication fix.
        let crafting_packet = CraftingDataPacket::with_clean(true);
        session.queue_post_start_game_packet(&crafting_packet);

        // Ported from: JavaFinishConfigurationTranslator (upstream commit
        // ba8eabb91e4efecbf8055b9570ed86ff71c893e8, "Fix stonecutter recipes being registered
        // multiple times (#6150)"). This packet is a reconfigure (e.g. a dimension-change
        // reconfigure cycle, not the initial login) once StartGame has already been sent. The
        // client's Bedrock crafting book was just wiped by the `cleanRecipes(true)` packet
        // above, so clear our recipe caches too - otherwise the recipes re-sent by the
        // upcoming JavaUpdateRecipesTranslator/JavaRecipeBookAddTranslator calls would be
        // treated as already-registered by the `has_java_recipe` dedup check and skipped,
        // silently losing recipes instead of duplicating them.
        //
        // Matches Java's `if (session.getStonecutterRecipes() != null)` guard: only clear if
        // recipes were actually received before (see `has_received_recipes` doc comment).
        if session.sent_spawn_packet() && session.recipe_cache().has_received_recipes() {
            // Java resets to `InventoryUtils.LAST_RECIPE_NET_ID + 1`, a constant reserving IDs
            // 1-4 for the always-sent `CARTOGRAPHY_RECIPES` (map extending/cloning/upgrading/
            // locking `MultiRecipeData`, not yet ported - see recipe_book_add.rs module docs).
            // We reserve nothing, so our equivalent baseline is 1.
            session.set_last_recipe_net_id(1);
            session.recipe_cache().clear_registered_recipes();
        }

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
