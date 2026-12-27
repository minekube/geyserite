//! What clients send may only be as long as Mojang and Cloudburst allow.
//! Ported from: org/cloudburstmc/protocol/bedrock/test/ServerboundStringLimitsTest.java
//! Ported from: org/cloudburstmc/protocol/bedrock/test/CraftResultsLimitTest.java
//! Ported from: org/cloudburstmc/protocol/bedrock/test/EncodingSettingsTest.java

#![expect(clippy::unwrap_used, reason = "it is a test")]

use bedrock_protocol_rs::packet::*;
use bedrock_protocol_rs::types::{DataStoreUpdate, DataStoreValue, StructureSettings};
use bytes::{Bytes, BytesMut};

/// `build` makes a packet with a text (or list) of the length, which is read again up to `limit`.
fn limit<P: VersionedPacket>(name: &str, max: usize, build: impl Fn(usize) -> P) {
    limit_in(&[2169, 2193, 2225], name, max, build);
}

fn limit_in<P: VersionedPacket>(versions: &[i32], name: &str, limit: usize, build: impl Fn(usize) -> P) {
    for &version in versions {
        let read = |len| {
            let mut buf = BytesMut::new();
            build(len).serialize(&mut buf, version).unwrap();
            P::deserialize(&mut buf.freeze(), version)
        };
        if let Err(error) = read(limit) {
            panic!("{version} {name}: {error}");
        }
        assert!(read(limit + 1).is_err(), "{version} {name}");
    }
}

fn text(len: usize) -> String {
    "a".repeat(len)
}

#[test]
fn texts_and_lists_of_clients_have_a_limit() {
    limit("command", 1000, |len| CommandRequestPacket { command: text(len), ..Default::default() });
    limit("structure name", 256, |len| StructureTemplateDataRequestPacket { name: text(len), ..Default::default() });
    limit("structure palette name", 256, |len| StructureTemplateDataRequestPacket {
        settings: StructureSettings { palette_name: text(len), ..Default::default() },
        ..Default::default()
    });
    limit("emotes", 6, |len| EmoteListPacket { piece_ids: vec![Default::default(); len], ..Default::default() });
    limit("sub chunks", 8192, |len| SubChunkRequestPacket {
        position_offsets: vec![Default::default(); len],
        ..Default::default()
    });
    limit("book page text", 768, |len| BookEditPacket { text: text(len), ..Default::default() });
    limit("book photo name", 768, |len| BookEditPacket { photo_name: text(len), ..Default::default() });
    let book = || BookEditPacket { action: BookEditAction::SignBook, ..Default::default() };
    limit("book title", 768, |len| BookEditPacket { title: text(len), ..book() });
    limit("book author", 768, |len| BookEditPacket { author: text(len), ..book() });
    limit("book xuid", 768, |len| BookEditPacket { xuid: text(len), ..book() });
    let request = |actions, filter_strings| ItemStackRequestPacket {
        requests: vec![ItemStackRequest { filter_strings, ..ItemStackRequest::new(0, actions) }],
    };
    limit("item stack request filter string", 1000, |len| request(vec![], vec![text(len)]));
    limit("craft results", 16, |len| {
        let result_items = vec![Default::default(); len];
        request(vec![ItemStackRequestAction::CraftResultsDeprecated { result_items, times_crafted: 1 }], vec![])
    });
    limit_in(&[2193], "pack setting name", 128, |len| ServerboundPackSettingChangePacket {
        pack_setting_name: text(len),
        ..Default::default()
    });
    limit("party id", 49, |len| PartyChangedPacket {
        party: Some(PartyInfo { party_id: text(len), is_party_leader: false }),
    });
    limit("party destination cookie", 2048, |len| PartyDestinationCookieResponsePacket {
        cookie: text(len),
        accepted: false,
    });
    let store = |update| ServerboundDataStorePacket { update };
    limit("data store name", 1000, |len| store(DataStoreUpdate { data_store_name: text(len), ..Default::default() }));
    limit("data store property", 1000, |len| store(DataStoreUpdate { property: text(len), ..Default::default() }));
    limit("data store path", 1000, |len| store(DataStoreUpdate { path: text(len), ..Default::default() }));
    limit("data store string", 5000, |len| {
        store(DataStoreUpdate { data: DataStoreValue::String(text(len)), ..Default::default() })
    });
    // The name has the property in it since 2259
    limit_in(&[2259], "data store name", 2000, |len| {
        store(DataStoreUpdate { data_store_name: text(len), ..Default::default() })
    });
    limit_in(&[2259], "chat text", 512, |len| ChatPacket {
        signed_chat: SignedChat { scan_text: text(len), ..Default::default() },
        ..Default::default()
    });
    limit_in(&[2259], "music name", 256, |len| ServerboundRequestOnlineMusicPlaybackPacket {
        request_id: 1,
        sound_event_name: text(len),
    });
}

#[test]
fn nbt_of_clients_has_a_limit() {
    // The position 0, 0, 0, an unnamed byte array and 2 MiB as its length
    let body = [0, 0, 0, 7, 0, 0x80, 0x80, 0x80, 0x02];
    assert!(BlockEntityDataPacket::deserialize(&mut Bytes::copy_from_slice(&body), 2193).is_err());
}
