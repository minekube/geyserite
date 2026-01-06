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

/// Translates Java player info remove packets
///
/// This removes player entities from the cache when they leave the server
/// or are otherwise removed from the player list.
pub struct JavaPlayerInfoRemoveTranslator;

impl PacketTranslator<ClientboundPlayerInfoRemovePacket> for JavaPlayerInfoRemoveTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundPlayerInfoRemovePacket) {
        // Collect UUIDs to remove from tab list
        let mut tab_list_uuids = Vec::new();

        {
            let mut entity_cache = session.entity_cache().write();

            for uuid in &packet.profile_ids {
                if let Some(player) = entity_cache.remove_player_entity(uuid) {
                    // Get the tab list UUID for the removal packet
                    let tab_list_uuid = player.tab_list_uuid();
                    tab_list_uuids.push(tab_list_uuid);

                    tracing::debug!(
                        "Removed player {} from cache (UUID: {}, Tab UUID: {})",
                        player.username().unwrap_or_default(),
                        uuid,
                        tab_list_uuid
                    );
                } else {
                    // Player wasn't in our cache - might be our own player or already removed
                    tracing::trace!(
                        "Player info remove for unknown player: {}",
                        uuid
                    );
                }
            }
        } // entity_cache lock dropped here

        // Send PlayerListPacket REMOVE to Bedrock client (if any players were removed)
        if !tab_list_uuids.is_empty() {
            use bedrockrs_proto::v786::packets::PlayerListPacket;
            use bedrockrs_proto::v786::enums::PlayerListPacketType;
            use bedrockrs_proto::v786::GamePackets;

            let packet = PlayerListPacket {
                action: PlayerListPacketType::Remove {
                    remove_player_list: tab_list_uuids,
                },
            };
            session.send_upstream_packet(GamePackets::PlayerList(packet));
        }
    }
}
