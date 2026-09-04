//! Java PlayerInfoRemove translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/player/JavaPlayerInfoRemoveTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/player/JavaPlayerInfoRemoveTranslator.java
//!
//! Handles player removal from the tab list. This removes the player entity
//! from our cache, but the actual entity despawn is handled separately by
//! RemoveEntities packets.

use geyserite_protocol_java::packets::clientbound::ClientboundPlayerInfoRemovePacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use crate::util::player_list_utils::batch_send_player_list_remove;

/// Translates Java player info remove packets
///
/// This removes player entities from the cache when they leave the server
/// or are otherwise removed from the player list.
///
/// Updated in upstream commit c8ccaf272 to only send remove packets for
/// entities that are actually listed (not for NPCs/skulls).
pub struct JavaPlayerInfoRemoveTranslator;

impl PacketTranslator<ClientboundPlayerInfoRemovePacket> for JavaPlayerInfoRemoveTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundPlayerInfoRemovePacket) {
        // Collect UUIDs to remove from tab list
        let mut tab_list_uuids = Vec::new();

        {
            let entity_cache = session.entity_cache().write();

            for uuid in &packet.profile_ids {
                // As the player entity is no longer present, we can remove the entry
                if let Some(player) = entity_cache.remove_player_entity(uuid) {
                    // Only unlist entities that are actually listed (c8ccaf272)
                    // NPCs and skulls have is_listed() = false and should not send remove packets
                    if !player.is_listed() {
                        continue;
                    }

                    // Just remove the entity's player list status
                    // Don't despawn the entity - the Java server will also take care of that
                    let tab_list_uuid = player.tab_list_uuid();
                    tab_list_uuids.push(tab_list_uuid);
                    let username = player.username().unwrap_or_default();

                    tracing::debug!(
                        "Removed player {} from cache (UUID: {}, Tab UUID: {})",
                        crate::privacy::runtime_detail(&username),
                        crate::privacy::runtime_detail(uuid),
                        crate::privacy::runtime_detail(&tab_list_uuid)
                    );
                }
            }
        } // entity_cache lock dropped here

        // Send PlayerListPacket REMOVE to Bedrock client (if any players were removed)
        if !tab_list_uuids.is_empty() {
            batch_send_player_list_remove(session, tab_list_uuids);
        }
    }
}
