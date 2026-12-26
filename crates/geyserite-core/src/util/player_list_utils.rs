//! Player list utilities for sending batched player list packets
//!
//! Ported from: org/geysermc/geyser/util/PlayerListUtils.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/PlayerListUtils.java

use bedrock_protocol_rs::packet::{
    write_added_entries, PlayerListAction, PlayerListEntry, PlayerListPacket, BUILD_PLATFORM_UNKNOWN,
};
use std::sync::LazyLock;
use uuid::Uuid;

use crate::session::GeyserSession;
use crate::skin::manager::SharedSkin;

/// More entries than this go into several packets
const MAX_PLAYER_LIST_PACKET_ENTRIES: usize = 1000;

/// Java puts [`MAX_PLAYER_LIST_PACKET_ENTRIES`] into a packet here as well, but every entry brings a
/// skin of up to 40 KB, and a whole packet has to be in memory to be sent. The client can't tell the
/// difference: each entry only adds its own player, the entries keep their order and the packets
/// their place among the others, and the client gets more than one packet for long lists anyway.
const MAX_ADDED_ENTRIES: usize = 16;

/// An entry that adds a player. Unlike [`PlayerListEntry`] it has no picture of its own, so it is
/// cheap to keep until the client gets it.
#[derive(Clone)]
pub struct SharedEntry {
    uuid: Uuid,
    entity_id: i64,
    name: String,
    xuid: String,
    skin: SharedSkin,
}

impl SharedEntry {
    fn build(&self) -> PlayerListEntry {
        PlayerListEntry {
            uuid: self.uuid,
            entity_id: self.entity_id,
            name: self.name.clone(),
            xuid: self.xuid.clone(),
            platform_chat_id: String::new(),
            build_platform: BUILD_PLATFORM_UNKNOWN,
            skin: self.skin.serialized(),
            teacher: false,
            host: false,
            sub_client: false,
            color: LIGHT_GRAY_ARGB,
            trusted_skin: true,
        }
    }

    /// About how many bytes it has on the wire, rather too many
    fn size(&self) -> usize {
        self.skin.size() + self.name.len() + self.xuid.len() + 64
    }
}

/// Adds the players to the list, with [`MAX_ADDED_ENTRIES`] in a packet. Each packet is written when
/// it is its turn to be sent.
///
/// Ported from: `PlayerListUtils.batchSendPlayerList`
pub fn batch_send_player_list_add(session: &GeyserSession, entries: Vec<SharedEntry>) {
    let mut entries = entries.into_iter().peekable();
    while entries.peek().is_some() {
        let entries: Vec<_> = entries.by_ref().take(MAX_ADDED_ENTRIES).collect();
        let size = entries.iter().map(SharedEntry::size).sum();
        session.send_large_packet::<PlayerListPacket>(size, move |buf, version, skins| {
            write_added_entries(entries.iter().map(SharedEntry::build), buf, version, skins)
        });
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

/// `java.awt.Color.LIGHT_GRAY` as an opaque ARGB value. The client gets the color of a player with
/// their waypoint, so all entries have this one, like in Java.
const LIGHT_GRAY_ARGB: u32 = 0xFFC0_C0C0;

/// Build a player list entry for a skull player entity
///
/// Ported from: `PlayerListUtils.forSkullPlayerEntity`
pub fn for_skull_player_entity(
    uuid: Uuid,
    username: &str,
    geyser_id: u64,
    skin: SharedSkin,
) -> SharedEntry {
    SharedEntry {
        uuid,
        entity_id: geyser_id as i64,
        name: username.to_string(),
        xuid: String::new(),
        skin,
    }
}

/// Build a player list entry manually with full control over all fields
pub fn build_entry_manually(
    session: &GeyserSession,
    uuid: Uuid,
    username: &str,
    geyser_id: u64,
    skin: SharedSkin,
) -> SharedEntry {
    // This attempts to find the XUID of the player so profile images show up for Xbox accounts
    let xuid = get_player_xuid(session, uuid);

    // If we are building a PlayerListEntry for our own session we use our AuthData UUID
    // instead of the Java UUID as Bedrock expects to get back its own provided UUID
    let entry_uuid = if session.player_uuid() == uuid {
        session.tab_list_uuid()
    } else {
        uuid
    };

    SharedEntry { uuid: entry_uuid, entity_id: geyser_id as i64, name: username.to_string(), xuid, skin }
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
    entry: SharedEntry,
    entity_uuid: Uuid,
    persistent: bool,
) {
    batch_send_player_list_add(session, vec![entry]);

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
    use crate::skin::provider::determine_fallback_skin_data;

    fn skin(session: &GeyserSession) -> SharedSkin {
        SharedSkin::new(session, determine_fallback_skin_data(Uuid::nil()))
    }

    fn entry(session: &GeyserSession, uuid: Uuid) -> SharedEntry {
        build_entry_manually(session, uuid, "Alex", 7, skin(session))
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
        let head = for_skull_player_entity(uuid, "", 7, skin(&session));
        for persistent in [true, false] {
            send_skin_using_player_list(&session, head.clone(), uuid, persistent);
            let mut sent = sent(&session).into_iter();
            let Some(PlayerListAction::Add(added)) = sent.next() else { panic!("not added") };
            assert_eq!(added.iter().map(|entry| entry.uuid).collect::<Vec<_>>(), [uuid]);
            let removed = (!persistent).then(|| PlayerListAction::Remove(vec![uuid]));
            assert_eq!(sent.collect::<Vec<_>>(), Vec::from_iter(removed));
        }
    }

    /// Who gets the same skins as others can't tell: the packets have the bytes they always had
    #[tokio::test]
    async fn skins_that_are_compressed_once_give_the_same_packets() {
        use bedrock_protocol_rs::network::{CompressionAlgorithm, PacketCodec};
        use bedrock_protocol_rs::packet::VersionedPacket;
        use bytes::Bytes;

        const PLAYERS: u128 = 40;
        let noise = |seed: u32, size: u32| (0..size).map(|at| ((at ^ seed).wrapping_mul(0x9E37_79B9) >> 25) as u8).collect::<Vec<_>>();
        let shown = |player: u128| {
            let mut shown = determine_fallback_skin_data(Uuid::from_u128(player));
            // Some have a skin of their own, one of them a large one, and the others share theirs
            match player % 4 {
                0 => shown.skin = crate::skin::types::Skin::new(format!("own {player}"), noise(player as u32, 64 * 64 * 4)),
                1 if player == 1 => shown.skin = crate::skin::types::Skin::new("large", noise(7, 128 * 128 * 4)),
                _ => {}
            }
            shown
        };
        let mut sizes = Vec::new();
        // The second one gets everything from the table, the entity ids differ
        for viewer in 1..=2 {
            let mut listener = crate::session::listener_for_test().await;
            let client = rak_rs::Client::default();
            let (client, connection) = tokio::join!(client.connect(listener.address()), listener.accept());
            let (client, session) = (client.unwrap(), GeyserSession::on_connection_for_test(connection.unwrap()));
            session.upstream().read().connection().enable_compression(256, 6).await;
            let entries = |session: &GeyserSession| -> Vec<_> {
                let skin = |player| SharedSkin::new(session, shown(player));
                let id = |player| 1000 * viewer + player as u64;
                (0..PLAYERS).map(|it| build_entry_manually(session, Uuid::from_u128(it), &format!("P{it}"), id(it), skin(it))).collect()
            };
            batch_send_player_list_add(&session, entries(&session));

            // As every packet was before, in one piece
            let version = session.upstream().read().codec_version();
            let expected: Vec<Bytes> = entries(&session)
                .chunks(MAX_ADDED_ENTRIES)
                .map(|entries| {
                    let mut data = bytes::BytesMut::new();
                    bedrock_protocol_rs::types::VarIntWrite::write_unsigned_var_int(&mut data, PlayerListPacket::packet_id());
                    let action = PlayerListAction::Add(entries.iter().map(SharedEntry::build).collect());
                    PlayerListPacket { action }.serialize(&mut data, version).unwrap();
                    data.freeze()
                })
                .collect();

            let mut codec = PacketCodec::new();
            codec.enable_compression(CompressionAlgorithm::Zlib, 256, 6);
            let (mut received, mut size) = (Vec::new(), 0);
            while received.len() < expected.len() {
                let batch = tokio::time::timeout(std::time::Duration::from_secs(20), client.recv()).await.unwrap().unwrap();
                size += batch.len();
                let packets = codec.decode_batch(batch.slice(1..)).unwrap();
                assert_eq!(packets.len(), 1, "each of them is a batch of its own");
                received.extend(packets);
            }
            assert!(received == expected, "viewer {viewer} got something else");
            let before: usize = expected.iter().map(|packet| codec.encode_batch(&[packet.clone()]).unwrap().len()).sum();
            sizes.push((size, before));
        }
        // The geometry is in each skin again, where the compression found it in the entry before
        assert!(sizes.iter().all(|(now, before)| *now < before + 40 * 600), "{sizes:?}");
    }
}
