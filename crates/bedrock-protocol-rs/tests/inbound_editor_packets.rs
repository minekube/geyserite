//! Raw-wire regression coverage for Cloudburst inbound editor/pick packets.

#![expect(clippy::unwrap_used, reason = "it is a test")]

use bedrock_protocol_rs::packet::*;
use bedrock_protocol_rs::types::*;
use bytes::BytesMut;

fn roundtrip<P: VersionedPacket>(packet: &P, version: i32) -> P {
    let mut bytes = BytesMut::new();
    packet.serialize(&mut bytes, version).unwrap();
    P::deserialize(&mut bytes.freeze(), version).unwrap()
}

#[test]
fn pick_packet_boundaries() {
    let block =
        BlockPickRequestPacket { block_position: Vector3i::new(-2, 70, 19), add_user_data: true, hotbar_slot: 7 };
    assert_eq!(roundtrip(&block, 291).block_position, block.block_position);
    let entity = EntityPickRequestPacket { runtime_entity_id: 99, hotbar_slot: 2, with_data: true };
    assert!(!roundtrip(&entity, 291).with_data);
    assert!(roundtrip(&entity, 465).with_data);
}

#[test]
fn book_edit_uses_varints() {
    let packet = BookEditPacket {
        action: BookEditAction::SwapPages,
        inventory_slot: 300,
        page_number: 400,
        secondary_page_number: 401,
        ..Default::default()
    };
    let decoded = roundtrip(&packet, 924);
    assert_eq!((decoded.inventory_slot, decoded.page_number, decoded.secondary_page_number), (300, 400, 401));
}
