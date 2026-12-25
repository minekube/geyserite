//! Java PlayerInfoUpdate translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/player/JavaPlayerInfoUpdateTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/player/JavaPlayerInfoUpdateTranslator.java
//!
//! Handles player list updates from the Java server, including adding new players
//! and updating their listed status in the tab list.

use std::sync::Arc;

use bedrock_protocol_rs::packet::{
    PlayerListAction, PlayerListPacket, PlayerListEntry,
    PlayerListSkin,
};
use geyserite_protocol_java::packets::clientbound::ClientboundPlayerInfoUpdatePacket;

use crate::entity::base::Entity;
use crate::entity::PlayerEntity;
use crate::session::GeyserSession;
use crate::skin::SkinManager;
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
                    // Update our own player's username and skin
                    if let Some(ref name) = name {
                        session.set_username(name.clone());
                        session.player_entity().base().set_nametag(name.clone());
                    }
                    session.player_entity().set_textures_property(textures_property);
                    tracing::debug!(
                        "Updated session player info: {}",
                        crate::privacy::runtime_detail(name.as_deref().unwrap_or("<missing>"))
                    );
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

                    let added = session.entity_cache().write().add_player_entity(player.clone());
                    if added {
                        session.scoreboard().player_registered(session, &player);
                    }

                    tracing::debug!(
                        "Added player entity: {} (UUID: {}, Geyser ID: {})",
                        crate::privacy::runtime_detail(name.as_deref().unwrap_or("Unknown")),
                        crate::privacy::runtime_detail(&uuid),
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
                    let player = session.player_entity();
                    if entry.listed {
                        let color = session
                            .waypoint_color(&uuid)
                            .map(|c| c.to_argb())
                            .unwrap_or(0xFFFF_FFFF);
                        let skin_entry = SkinManager::build_cached_entry(
                            session,
                            uuid,
                            &session.username(),
                            player.base().geyser_id(),
                            player.textures_property().as_deref(),
                            color,
                        );
                        session.send_packet(&PlayerListPacket::add(vec![
                            convert_to_protocol_entry(&skin_entry),
                        ]));
                    } else if player.is_listed() {
                        session.send_packet(&PlayerListPacket::remove(vec![session.tab_list_uuid()]));
                    }
                    player.set_listed(entry.listed);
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
                        // Build the player list entry using SkinManager. Matches Java's
                        // `SkinManager.buildEntryFromCachedSkin`, which tints the entry with
                        // this player's waypoint color if one is tracked, else opaque white.
                        let color = session
                            .waypoint_color(&uuid)
                            .map(|c| c.to_argb())
                            .unwrap_or(0xFFFF_FFFF);
                        let skin_entry = SkinManager::build_cached_entry(
                            session,
                            player.base().uuid(),
                            &username,
                            player.base().geyser_id(),
                            player.textures_property().as_deref(),
                            color,
                        );

                        // Convert to bedrock-protocol-rs types
                        let bedrock_entry = convert_to_protocol_entry(&skin_entry);

                        let packet = PlayerListPacket {
                            action: PlayerListAction::Add(vec![bedrock_entry]),
                        };
                        session.send_packet(&packet);

                        // Handle waypoint listing - hide player on locator bar if no waypoint,
                        // or switch a fake-player-backed waypoint over to this real entity.
                        session.waypoint_list_player(&player);

                        tracing::debug!(
                            "Player {} added to tab list",
                            crate::privacy::runtime_detail(&username)
                        );
                    } else if !entry.listed && was_listed {
                        // Player was removed from tab list
                        let packet = PlayerListPacket {
                            action: PlayerListAction::Remove(vec![tab_list_uuid]),
                        };
                        session.send_packet(&packet);

                        // Handle waypoint unlisting - a waypoint tracking this player switches
                        // from the real entity back to a fake player-list-backed one.
                        session.waypoint_unlist_player(&player);

                        tracing::debug!(
                            "Player {} removed from tab list",
                            crate::privacy::runtime_detail(&username)
                        );
                    }
                } else {
                    tracing::debug!(
                        "Ignoring player info update for unknown player: {}",
                        crate::privacy::runtime_detail(&uuid)
                    );
                }
            }
        }

        // Handle UPDATE_GAME_MODE action
        // Note: Java Geyser doesn't handle this action - game mode changes for
        // other players don't require special handling on Bedrock. Our own game
        // mode is updated via JavaGameEventTranslator (CHANGE_GAME_MODE event).
        if actions.has_update_game_mode() {
            for entry in &packet.entries {
                tracing::trace!(
                    "Player {} game mode updated to {:?}",
                    crate::privacy::runtime_detail(&entry.profile_id),
                    entry.game_mode
                );
            }
        }
    }
}

/// Convert from SkinManager's PlayerListEntry to bedrock-protocol-rs PlayerListEntry
///
/// Also used by `WaypointCache::update_player_entry` (resending a player's tab-list
/// entry with an updated waypoint tint color).
pub(crate) fn convert_to_protocol_entry(entry: &crate::skin::manager::PlayerListEntry) -> PlayerListEntry {
    PlayerListEntry {
        uuid: entry.uuid,
        entity_id: entry.entity_id as i64,
        name: entry.name.clone(),
        xuid: entry.xuid.clone(),
        platform_chat_id: entry.platform_chat_id.clone(),
        build_platform: bedrock_protocol_rs::packet::BUILD_PLATFORM_UNKNOWN,
        skin: convert_to_protocol_skin(&entry.skin),
        teacher: entry.is_teacher,
        host: false,
        sub_client: false,
        color: entry.color,
        trusted_skin: entry.trusted_skin,
    }
}

/// Convert from SkinManager's SerializedSkin to bedrock-protocol-rs PlayerListSkin
fn convert_to_protocol_skin(skin: &crate::skin::manager::SerializedSkin) -> PlayerListSkin {
    PlayerListSkin {
        skin_id: skin.skin_id.clone(),
        play_fab_id: String::new(),
        skin_resource_patch: skin.skin_resource_patch.clone(),
        skin_width: skin.skin_width,
        skin_height: skin.skin_height,
        skin_data: skin.skin_data.clone(),
        animations: Vec::new(),
        cape_width: skin.cape_width,
        cape_height: skin.cape_height,
        cape_data: skin.cape_data.clone(),
        geometry_data: skin.geometry_data.clone(),
        geometry_data_engine_version: skin.geometry_data_engine_version.clone(),
        animation_data: String::new(),
        cape_id: skin.cape_id.clone(),
        full_skin_id: skin.full_skin_id.clone(),
        arm_size: String::from("wide"),
        skin_color: String::new(),
        persona_pieces: Vec::new(),
        tint_colors: Vec::new(),
        premium: skin.premium,
        persona: false,
        cape_on_classic: false,
        primary_user: false,
        override_arm_size: true,
        trusted: true,
        profile_hash: String::new(),
    }
}
