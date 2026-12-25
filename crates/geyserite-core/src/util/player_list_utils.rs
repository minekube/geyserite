//! Player list utilities for sending batched player list packets
//!
//! Ported from: org/geysermc/geyser/util/PlayerListUtils.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/PlayerListUtils.java

use bedrock_protocol_rs::packet::{PlayerListAction, PlayerListEntry, PlayerListPacket, PlayerListSkin};
use std::sync::LazyLock;
use uuid::Uuid;

use crate::session::GeyserSession;

const MAX_PLAYER_LIST_PACKET_ENTRIES: usize = 1000;

/// Player list action type (maps to Java's PlayerListPacket.Action)
#[derive(Debug, Clone, Copy)]
pub enum PlayerListActionType {
    /// Add players to the list
    Add,
    /// Remove players from the list
    Remove,
}

/// Sends a player list packet to the client with the given entries.
/// If there are too many provided entries, multiple packets will be sent.
///
/// # Arguments
/// * `session` - The Geyser session
/// * `entries` - The list of player list packet entries to send
/// * `action` - The action to perform with the player list
pub fn batch_send_player_list_add(
    session: &GeyserSession,
    entries: Vec<PlayerListEntry>,
) {
    if entries.len() > MAX_PLAYER_LIST_PACKET_ENTRIES {
        let batches =
            entries.len() / MAX_PLAYER_LIST_PACKET_ENTRIES
                + if entries.len() % MAX_PLAYER_LIST_PACKET_ENTRIES > 0 {
                    1
                } else {
                    0
                };

        for i in 0..batches {
            let start = i * MAX_PLAYER_LIST_PACKET_ENTRIES;
            let end = std::cmp::min(start + MAX_PLAYER_LIST_PACKET_ENTRIES, entries.len());

            let packet = PlayerListPacket {
                action: PlayerListAction::Add(entries[start..end].to_vec()),
            };
            session.send_packet(&packet);
        }
    } else {
        let packet = PlayerListPacket {
            action: PlayerListAction::Add(entries),
        };
        session.send_packet(&packet);
    }
}

/// Sends a player list removal packet to the client with the given UUIDs.
/// If there are too many provided UUIDs, multiple packets will be sent.
///
/// # Arguments
/// * `session` - The Geyser session
/// * `uuids` - The list of player UUIDs to remove
pub fn batch_send_player_list_remove(
    session: &GeyserSession,
    uuids: Vec<Uuid>,
) {
    if uuids.len() > MAX_PLAYER_LIST_PACKET_ENTRIES {
        let batches =
            uuids.len() / MAX_PLAYER_LIST_PACKET_ENTRIES
                + if uuids.len() % MAX_PLAYER_LIST_PACKET_ENTRIES > 0 {
                    1
                } else {
                    0
                };

        for i in 0..batches {
            let start = i * MAX_PLAYER_LIST_PACKET_ENTRIES;
            let end = std::cmp::min(start + MAX_PLAYER_LIST_PACKET_ENTRIES, uuids.len());

            let packet = PlayerListPacket {
                action: PlayerListAction::Remove(uuids[start..end].to_vec()),
            };
            session.send_packet(&packet);
        }
    } else {
        let packet = PlayerListPacket {
            action: PlayerListAction::Remove(uuids),
        };
        session.send_packet(&packet);
    }
}

/// `java.awt.Color.LIGHT_GRAY` as an opaque ARGB value
const LIGHT_GRAY_ARGB: u32 = 0xFFC0_C0C0;

/// Build a player list entry for a skull player entity
///
/// Added in upstream commit c8ccaf272 for NPC skin loading. Matches Java's
/// `PlayerListUtils.forSkullPlayerEntity`, which always tints the entry
/// `Color.LIGHT_GRAY` (not configurable).
pub fn for_skull_player_entity(
    uuid: Uuid,
    username: &str,
    geyser_id: u64,
    skin: PlayerListSkin,
) -> PlayerListEntry {
    PlayerListEntry {
        uuid,
        entity_id: geyser_id as i64,
        name: username.to_string(),
        xuid: String::new(),
        platform_chat_id: String::new(),
        build_platform: bedrock_protocol_rs::packet::BUILD_PLATFORM_UNKNOWN,
        skin,
        teacher: false,
        host: false,
        sub_client: false,
        color: LIGHT_GRAY_ARGB,
        trusted_skin: true,
    }
}

/// Build a player list entry manually with full control over all fields
///
/// Moved from SkinManager in upstream commit c8ccaf272. `color` is the
/// name/locator-bar tint, as a fully-opaque ARGB value (matches Java's
/// `PlayerListUtils.buildEntryManually(..., Color color)`).
pub fn build_entry_manually(
    session: &GeyserSession,
    uuid: Uuid,
    username: &str,
    geyser_id: u64,
    skin: PlayerListSkin,
    color: u32,
) -> PlayerListEntry {
    // This attempts to find the XUID of the player so profile images show up for Xbox accounts
    let xuid = get_player_xuid(session, uuid);

    // If we are building a PlayerListEntry for our own session we use our AuthData UUID
    // instead of the Java UUID as Bedrock expects to get back its own provided UUID
    let entry_uuid = if session.player_uuid() == uuid {
        session.tab_list_uuid()
    } else {
        uuid
    };

    PlayerListEntry {
        uuid: entry_uuid,
        entity_id: geyser_id as i64,
        name: username.to_string(),
        xuid,
        platform_chat_id: String::new(),
        build_platform: bedrock_protocol_rs::packet::BUILD_PLATFORM_UNKNOWN,
        skin,
        teacher: false,
        host: false,
        sub_client: false,
        color,
        trusted_skin: true,
    }
}

/// Send skin using player list add/remove sequence
///
/// For entities that are not listed on the player list (like skulls and mannequins),
/// we need to temporarily add them to the player list, send the skin, then remove them.
///
/// Added in upstream commit c8ccaf272 for NPC skin loading.
///
/// # Arguments
/// * `session` - The Geyser session
/// * `entry` - The player list entry with skin data
/// * `entity_uuid` - The entity's UUID for the remove packet
/// * `persistent` - If true, don't remove from player list (entity stays listed)
pub fn send_skin_using_player_list(
    session: &GeyserSession,
    entry: PlayerListEntry,
    entity_uuid: Uuid,
    persistent: bool,
) {
    let add_packet = PlayerListPacket {
        action: PlayerListAction::Add(vec![entry]),
    };
    session.send_packet(&add_packet);

    if !persistent {
        let remove_packet = PlayerListPacket {
            action: PlayerListAction::Remove(vec![entity_uuid]),
        };
        session.send_packet(&remove_packet);
    }
}

/// Whether Bedrock should only see the players near it in the player list, because PlayStation
/// clients can crash with a long one when the chat is opened. Java Geyser has the system property
/// `Geyser.NoPlayerListPS` for it.
///
/// Ported from: `PlayerListUtils.shouldLimitPlayerListEntries`
pub fn should_limit_player_list_entries(session: &GeyserSession) -> bool {
    static HIDE_PLAYER_LIST_PS: LazyLock<bool> = LazyLock::new(|| {
        std::env::var("GEYSER_NO_PLAYER_LIST_PS").is_ok_and(|value| value.eq_ignore_ascii_case("true"))
    });
    *HIDE_PLAYER_LIST_PS && session.device_os() == crate::auth::DeviceOS::PlayStation
}

/// Get XUID for a player (for Xbox profile pictures)
fn get_player_xuid(session: &GeyserSession, player_uuid: Uuid) -> String {
    // Try to find the player's session to get their XUID
    if let Some(player_session) = crate::skin::provider::connection_by_uuid(&player_uuid) {
        if let Some(xuid) = player_session.xuid() {
            return xuid.to_string();
        }
    }

    // If this is the session's own player, use their XUID
    if session.player_uuid() == player_uuid {
        return session.xuid().unwrap_or_default().to_string();
    }

    // For UUID version 0 (Bedrock players), extract XUID from least significant bits
    if player_uuid.get_version_num() == 0 {
        return ((player_uuid.as_u128() as u64) as i64).to_string();
    }

    String::new()
}
