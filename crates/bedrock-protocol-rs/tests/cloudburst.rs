//! Reads what Cloudburst's own codec wrote and writes the same bytes again
//!
//! `fixtures/cloudburst.tsv` holds random packets of every version, one per line: version, packet
//! name, id and the bytes in hex. `tools/java-wire-vectors/BedrockVectors.java` makes more of them, and
//! `CLOUDBURST_VECTORS` names another file to check instead.

#![expect(clippy::unwrap_used, reason = "it is a test")]

use std::collections::BTreeMap;
use std::panic::catch_unwind;

use bedrock_protocol_rs::codec::codec;
use bytes::{Bytes, BytesMut};

fn hex(text: &str) -> Vec<u8> {
    (0..text.len()).step_by(2).map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap()).collect()
}

/// These have a map or a JSON object in them. Java writes the entries in another order.
const UNORDERED: [&str; 6] = [
    "AddEntityPacket",
    "AddItemEntityPacket",
    "AddPlayerPacket",
    "SetEntityDataPacket",
    "LoginPacket",
    "SubClientLoginPacket",
];

fn check(version: i32, name: &str, id: u32, bytes: &[u8]) -> Result<String, String> {
    let codec = codec(version).ok_or("unknown version")?;
    let mut buf = Bytes::copy_from_slice(bytes);
    let packet = codec.try_decode(&mut buf, id).map_err(|e| format!("can't read it: {e}"))?;
    if !buf.is_empty() {
        return Err(format!("leaves {} bytes of {packet:?}", buf.len()));
    }
    let mut written = BytesMut::new();
    codec.try_encode(&mut written, packet.as_ref()).map_err(|e| format!("can't write it: {e}"))?;
    // The entries of a map or a compound come in any order
    let sorted = |bytes: &[u8]| {
        let mut bytes = bytes.to_vec();
        bytes.sort_unstable();
        bytes
    };
    if UNORDERED.contains(&name) {
        if !name.contains("Login") && sorted(&written) != sorted(bytes) {
            return Err(format!("writes {written:02x?} for {packet:?}"));
        }
        let again = codec
            .try_decode(&mut written.clone().freeze(), id)
            .map_err(|e| format!("can't read its own bytes: {e}"))?;
        return if format!("{again:?}") == format!("{packet:?}") {
            Ok(format!("{packet:?}"))
        } else {
            Err(format!("reads {packet:?} but writes {again:?}"))
        };
    }
    if name == "LevelEventGenericPacket" && sorted(&written) == sorted(bytes) {
        return Ok(name.to_string());
    }
    if written != bytes {
        let at = written.iter().zip(bytes).take_while(|(a, b)| a == b).count();
        return Err(format!("writes {written:02x?}, different from byte {at} on, for {packet:?}"));
    }
    Ok(format!("{packet:?}"))
}

#[test]
fn every_packet_has_the_bytes_of_cloudburst() {
    let path = std::env::var("CLOUDBURST_VECTORS")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/cloudburst.tsv").into());
    let vectors = std::fs::read_to_string(&path).unwrap();
    let mut failures: BTreeMap<(&str, &str), (usize, String)> = BTreeMap::new();
    let mut dump = String::new();
    for line in vectors.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let [version, name, id, bytes, ..] = fields[..] else { panic!("{line}") };
        let bytes = hex(bytes);
        let (number, id) = (version.split('_').next().unwrap().parse().unwrap(), id.parse().unwrap());
        let result = catch_unwind(|| check(number, name, id, &bytes)).unwrap_or_else(|_| Err("panics".into()));
        match result {
            Ok(text) => dump.push_str(&format!("{line}\t{text}\n")),
            Err(why) => {
                let failure = failures.entry((name, version)).or_insert_with(|| (0, format!("{bytes:02x?}: {why}")));
                failure.0 += 1;
            }
        }
    }
    if let Ok(path) = std::env::var("CLOUDBURST_DUMP") {
        std::fs::write(path, dump).unwrap();
    }
    let report: Vec<_> =
        failures.iter().map(|((name, version), (count, why))| format!("{name} {version} x{count}: {why}")).collect();
    assert!(report.is_empty(), "{} packets differ\n{}", report.len(), report.join("\n"));
}

/// Cut packets and packets with wrong bytes are errors, or other packets, but never a panic.
#[test]
fn damaged_packets_do_not_panic() {
    let path = std::env::var("CLOUDBURST_VECTORS")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/cloudburst.tsv").into());
    let vectors = std::fs::read_to_string(&path).unwrap();
    let mut panics: BTreeMap<(String, String), String> = BTreeMap::new();
    for line in vectors.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let [version, name, id, bytes, ..] = fields[..] else { panic!("{line}") };
        let (bytes, id) = (hex(bytes), id.parse().unwrap());
        let codec = codec(version.split('_').next().unwrap().parse().unwrap()).unwrap();
        let mut read = |bytes: Vec<u8>| {
            let mut buf = Bytes::from(bytes.clone());
            if catch_unwind(move || drop(codec.try_decode(&mut buf, id))).is_err() {
                panics.entry((name.into(), version.into())).or_insert_with(|| format!("{bytes:02x?}"));
            }
        };
        for at in 0..bytes.len() {
            read(bytes[..at].to_vec());
            for value in [0xff, 0x7f, bytes[at].wrapping_add(1)] {
                let mut damaged = bytes.clone();
                damaged[at] = value;
                read(damaged);
            }
            // A length of 2^32 - 1
            read([&bytes[..at], &[0xff, 0xff, 0xff, 0xff, 0xf], &bytes[at + 1..]].concat());
        }
    }
    assert!(panics.is_empty(), "{} packets panic\n{panics:#?}", panics.len());
}

/// What a Bedrock Dedicated Server sent, which Cloudburst's own tests read too.
/// Ported from: org/cloudburstmc/protocol/bedrock/test/EventSerializationTest.java
#[test]
fn events_of_a_real_server() {
    for (bytes, event) in [
        ("b7feffffdf0120010b1328fe", "ComposterInteract { block_interaction_type: CompostItemPlace, item_id: -472 }"),
        ("b7feffffdf0120010b1428fe", "ComposterInteract { block_interaction_type: RecoveredBonemeal, item_id: -472 }"),
        ("b7feffffdf010a01050014000600", "CauldronUsed { color: 0, potion_id: 20, fill_level: 6 }"),
        ("b7feffffdf011e010a0d6d01", "CauldronInteract { block_interaction_type: Filled, item_id: 365 }"),
        ("b7feffffdf011e010a0e6b01", "CauldronInteract { block_interaction_type: Emptied, item_id: 363 }"),
        ("b7feffffdf01020101affdffffdf01051a0007", "EntityInteract { interacted_entity_id: -30064770904, interaction_type: 5, legacy_entity_type_id: 13, variant: 0, palette_color: 7 }"),
        ("fdffffffdf800120010b141801", "ComposterInteract { block_interaction_type: RecoveredBonemeal, item_id: 280 }"),
    ] {
        let read = check(2193, "EventPacket", 65, &hex(bytes)).unwrap();
        assert!(read.contains(event), "{read}");
    }
}
