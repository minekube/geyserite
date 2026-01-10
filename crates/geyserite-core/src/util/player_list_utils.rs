//! Player list utilities for sending batched player list packets
//!
//! Ported from: org/geysermc/geyser/util/PlayerListUtils.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/PlayerListUtils.java

use bedrock_protocol_rs::packet::{PlayerListAction, PlayerListEntry, PlayerListPacket};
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
