//! Player list utilities for sending batched player list packets
//!
//! Ported from: org/geysermc/geyser/util/PlayerListUtils.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/PlayerListUtils.java

use bedrock_protocol_rs::packet::{PlayerListAction, PlayerListEntry, PlayerListPacket, PlayerListSkin};
use std::sync::LazyLock;
use uuid::Uuid;

use crate::session::GeyserSession;

/// More entries than this go into several packets
const MAX_PLAYER_LIST_PACKET_ENTRIES: usize = 1000;

/// Adds players to the list of the client, in several packets if there are many.
///
/// Ported from: `PlayerListUtils.batchSendPlayerList`
pub fn batch_send_player_list_add(session: &GeyserSession, entries: Vec<PlayerListEntry>) {
    for part in entries.chunks(MAX_PLAYER_LIST_PACKET_ENTRIES) {
        session.send_packet(&PlayerListPacket { action: PlayerListAction::Add(part.to_vec()) });
    }
}

/// Removes players from the list of the client, in several packets if there are many.
///
/// Ported from: `PlayerListUtils.batchSendPlayerList`
pub fn batch_send_player_list_remove(session: &GeyserSession, uuids: Vec<Uuid>) {
    for part in uuids.chunks(MAX_PLAYER_LIST_PACKET_ENTRIES) {
        session.send_packet(&PlayerListPacket { action: PlayerListAction::Remove(part.to_vec()) });
    }
}

/// `java.awt.Color.LIGHT_GRAY` as an opaque ARGB value
pub(crate) const LIGHT_GRAY_ARGB: u32 = 0xFFC0_C0C0;

/// Build a player list entry for a skull player entity
///
/// Ported from: `PlayerListUtils.forSkullPlayerEntity`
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
/// `color` is an opaque ARGB value. Java always has `Color.LIGHT_GRAY` here, because it's only used
/// by clients that upstream has dropped and we have not, see `skin::manager`.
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::{AuthChainData, AuthPayloadKind, IdentityData};

    fn entry(session: &GeyserSession, uuid: Uuid) -> PlayerListEntry {
        build_entry_manually(session, uuid, "Alex", 7, PlayerListSkin::default(), LIGHT_GRAY_ARGB)
    }

    fn sent(session: &GeyserSession) -> Vec<PlayerListAction> {
        session.take_sent::<PlayerListPacket>().into_iter().map(|packet| packet.action).collect()
    }

    #[tokio::test]
    async fn a_long_list_goes_out_in_parts() {
        let session = GeyserSession::for_test().await;
        for (count, sizes) in
            [(1, &[1][..]), (1000, &[1000]), (1001, &[1000, 1]), (2500, &[1000, 1000, 500])]
        {
            let uuids: Vec<_> = (0..count).map(Uuid::from_u128).collect();
            batch_send_player_list_remove(&session, uuids.clone());
            let parts: Vec<_> = sent(&session)
                .into_iter()
                .map(|action| match action {
                    PlayerListAction::Remove(part) => part,
                    PlayerListAction::Add(_) => panic!("nobody is added"),
                })
                .collect();
            assert_eq!(parts.iter().map(Vec::len).collect::<Vec<_>>(), sizes);
            assert_eq!(parts.concat(), uuids);
        }
    }

    #[tokio::test]
    async fn bedrock_players_have_their_xuid() {
        let session = GeyserSession::for_test().await;
        // The UUIDs of Floodgate have the XUID in the lower half
        let xuid = 2_535_412_345_678_901_u64;
        let bedrock = entry(&session, Uuid::from_u128(xuid.into()));
        assert_eq!(bedrock.xuid, xuid.to_string());
        let java = Uuid::parse_str("853c80ef-3c37-49fd-aa49-938b674adae6").unwrap();
        assert_eq!(entry(&session, java).xuid, "");
        assert_eq!((entry(&session, java).uuid, entry(&session, java).entity_id), (java, 7));
    }

    /// Bedrock knows itself only by the UUID it logged in with
    #[tokio::test]
    async fn the_own_player_has_the_uuid_of_the_client() {
        let session = GeyserSession::for_test().await;
        let (java, bedrock) = (Uuid::from_u128(4 << 76 | 1), Uuid::from_u128(4 << 76 | 2));
        session.set_auth_chain_data(AuthChainData {
            payload_kind: AuthPayloadKind::CertificateChain,
            identity: IdentityData {
                xuid: "2535".to_string(),
                uuid: bedrock,
                ..Default::default()
            },
            xbox_authed: true,
            chain: vec![],
            token: None,
            client_data_jwt: String::new(),
        });
        session.set_uuid(java);
        let own = entry(&session, java);
        assert_eq!((own.uuid, own.xuid.as_str()), (bedrock, "2535"));
    }

    /// Only the skin of a head or mannequin should arrive, not a player in the list
    #[tokio::test]
    async fn a_skin_without_a_player_leaves_the_list_again() {
        let session = GeyserSession::for_test().await;
        let uuid = Uuid::from_u128(5);
        let head = for_skull_player_entity(uuid, "", 7, PlayerListSkin::default());
        for persistent in [true, false] {
            send_skin_using_player_list(&session, head.clone(), uuid, persistent);
            let mut sent = sent(&session).into_iter();
            let Some(PlayerListAction::Add(added)) = sent.next() else { panic!("not added") };
            assert_eq!(added.iter().map(|entry| entry.uuid).collect::<Vec<_>>(), [uuid]);
            let removed = (!persistent).then(|| PlayerListAction::Remove(vec![uuid]));
            assert_eq!(sent.collect::<Vec<_>>(), Vec::from_iter(removed));
        }
    }
}
