//! What clients send may only be as long as Mojang and Cloudburst allow.
//! Ported from: org/cloudburstmc/protocol/bedrock/test/ServerboundStringLimitsTest.java

use bedrock_protocol_rs::packet::*;
use bedrock_protocol_rs::types::{DataStoreUpdate, DataStoreValue, StructureSettings};
use bytes::BytesMut;

/// `build` makes a packet with a text (or list) of the length, which is read again up to `limit`.
fn limit<P: VersionedPacket>(name: &str, limit: usize, build: impl Fn(usize) -> P) {
    let read = |len| {
        let mut buf = BytesMut::new();
        build(len).serialize(&mut buf, 2169).unwrap();
        P::deserialize(&mut buf.freeze(), 2169)
    };
    if let Err(error) = read(limit) {
        panic!("{name}: {error}");
    }
    assert!(read(limit + 1).is_err(), "{name}");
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
    let store = |update| ServerboundDataStorePacket { update };
    limit("data store name", 1000, |len| store(DataStoreUpdate { data_store_name: text(len), ..Default::default() }));
    limit("data store property", 1000, |len| store(DataStoreUpdate { property: text(len), ..Default::default() }));
    limit("data store path", 1000, |len| store(DataStoreUpdate { path: text(len), ..Default::default() }));
    limit("data store string", 5000, |len| {
        store(DataStoreUpdate { data: DataStoreValue::String(text(len)), ..Default::default() })
    });
}
