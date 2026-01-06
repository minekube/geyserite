//! Java PlayerInfoUpdate translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/player/JavaPlayerInfoUpdateTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/player/JavaPlayerInfoUpdateTranslator.java
//!
//! Handles player list updates from the Java server, including adding new players
//! and updating their listed status in the tab list.

use std::sync::Arc;

use geyserite_protocol_java::packets::clientbound::ClientboundPlayerInfoUpdatePacket;

use crate::entity::{Entity, PlayerEntity};
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java player info update packets
///
/// This handles:
/// - ADD_PLAYER: Creates new PlayerEntity instances in the cache
/// - UPDATE_LISTED: Updates whether players appear in the tab list
pub struct JavaPlayerInfoUpdateTranslator;

impl PacketTranslator<ClientboundPlayerInfoUpdatePacket> for JavaPlayerInfoUpdateTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundPlayerInfoUpdatePacket) {
        let actions = packet.actions;

        // Get the session player's UUID for comparison
        let session_uuid = session.player_entity().base().uuid();

        // Handle ADD_PLAYER action
        if actions.has_add_player() {
            for entry in &packet.entries {
                let uuid = entry.profile_id;
                let name = entry.name.clone();

                // Get textures property if present
                let textures_property = entry
                    .properties
                    .iter()
                    .find(|p| p.name == "textures")
                    .map(|p| p.value.clone());

                // Check if this is the session's own player
                let is_self = uuid == session_uuid;

                if is_self {
                    // Update our own player's username
                    if let Some(ref name) = name {
                        session.player_entity().base().set_nametag(name.clone());
                    }
                    tracing::debug!("Updated session player info: {:?}", name);
                } else {
                    // Create a new player entity for other players
                    let entity_cache = session.entity_cache().read();
                    let geyser_id = entity_cache.next_entity_id();
                    drop(entity_cache);

                    let player = Arc::new(PlayerEntity::new(
                        geyser_id,
                        uuid,
                        name.clone(),
                        textures_property,
                    ));

                    session.entity_cache().write().add_player_entity(player);

                    tracing::debug!(
                        "Added player entity: {} (UUID: {}, Geyser ID: {})",
                        name.as_deref().unwrap_or("Unknown"),
                        uuid,
                        geyser_id
                    );
                }
            }
        }

        // Handle UPDATE_LISTED action
        if actions.has_update_listed() {
            for entry in &packet.entries {
                let uuid = entry.profile_id;

                // Check if this is the session's own player
                let is_self = uuid == session_uuid;

                if is_self {
                    // We don't need to update our own listed status
                    continue;
                }

                // Find the player entity and update their listed status
                let entity_cache = session.entity_cache().read();
                if let Some(player) = entity_cache.get_player_entity(&uuid) {
                    let was_listed = player.is_listed();
                    player.set_listed(entry.listed);
                    let tab_list_uuid = player.tab_list_uuid();
                    let username = player.username().unwrap_or_default().to_string();
                    drop(entity_cache); // Release lock before sending packet

                    if entry.listed && !was_listed {
                        // Player was added to tab list
                        // TODO: Send PlayerListPacket ADD to Bedrock client
                        // This requires SerializedSkin which is complex to construct
                        tracing::debug!(
                            "Player {} added to tab list",
                            username
                        );
                    } else if !entry.listed && was_listed {
                        // Player was removed from tab list
                        use bedrockrs_proto::v786::packets::PlayerListPacket;
                        use bedrockrs_proto::v786::enums::PlayerListPacketType;
                        use bedrockrs_proto::v786::GamePackets;

                        let packet = PlayerListPacket {
                            action: PlayerListPacketType::Remove {
                                remove_player_list: vec![tab_list_uuid],
                            },
                        };
                        session.send_upstream_packet(GamePackets::PlayerList(packet));
                        tracing::debug!(
                            "Player {} removed from tab list",
                            username
                        );
                    }
                } else {
                    tracing::debug!(
                        "Ignoring player info update for unknown player: {}",
                        uuid
                    );
                }
            }
        }

        // Handle UPDATE_GAME_MODE action
        if actions.has_update_game_mode() {
            for entry in &packet.entries {
                let uuid = entry.profile_id;

                // Check if this is the session's own player
                let is_self = uuid == session_uuid;

                if is_self {
                    // Our game mode is handled by other packets
                    continue;
                }

                // TODO: Update player game mode for spectator-related behavior
                tracing::trace!(
                    "Player {} game mode updated to {:?}",
                    uuid,
                    entry.game_mode
                );
            }
        }
    }
}
