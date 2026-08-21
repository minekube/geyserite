//! Raw-wire regression coverage for Cloudburst inbound editor/pick packets.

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
    let block = BlockPickRequestPacket { block_position: Vector3i::new(-2, 70, 19), add_user_data: true, hotbar_slot: 7 };
    assert_eq!(roundtrip(&block, 291).block_position, block.block_position);
    let entity = EntityPickRequestPacket { runtime_entity_id: 99, hotbar_slot: 2, with_data: true };
    assert!(!roundtrip(&entity, 291).with_data);
    assert!(roundtrip(&entity, 465).with_data);
}

#[test]
fn book_edit_v924_varint_boundary() {
    let packet = BookEditPacket { action: BookEditAction::SwapPages, inventory_slot: 300, page_number: 400, secondary_page_number: 401, ..Default::default() };
    assert!(packet.serialize(&mut BytesMut::new(), 859).is_err());
    let decoded = roundtrip(&packet, 924);
    assert_eq!((decoded.inventory_slot, decoded.page_number, decoded.secondary_page_number), (300, 400, 401));
}

#[test]
fn command_block_v361_and_v776_boundaries() {
    let packet = CommandBlockUpdatePacket { is_block: true, block_position: Vector3i::new(1, 64, -1), mode: CommandBlockMode::Chain, command: "say hi".into(), filtered_name: "filtered".into(), tick_delay: 20, executing_on_first_tick: true, ..Default::default() };
    let v291 = roundtrip(&packet, 291); assert_eq!(v291.tick_delay, 0); assert!(v291.filtered_name.is_empty());
    let v361 = roundtrip(&packet, 361); assert_eq!(v361.tick_delay, 20); assert!(v361.filtered_name.is_empty());
    assert_eq!(roundtrip(&packet, 776).filtered_name, "filtered");
}

#[test]
fn structure_template_and_block_boundaries() {
    let settings = StructureSettings { palette_name: "p".into(), size: Vector3i::new(3, 4, 5), offset: Vector3i::new(-1, 0, 2), animation_mode: StructureAnimationMode::Blocks, animation_seconds: 2.0, pivot: Vector3f::new(1.0, 2.0, 3.0), non_ticking_players_and_ticking_areas_enabled: false, ..Default::default() };
    let request = StructureTemplateDataRequestPacket { name: "test".into(), position: Vector3i::new(1, 2, 3), settings: settings.clone(), operation: StructureTemplateRequestOperation::QuerySavedStructure };
    assert!(request.serialize(&mut BytesMut::new(), 291).is_err());
    assert_eq!(roundtrip(&request, 503).settings.pivot, settings.pivot);
    let update = StructureBlockUpdatePacket { block_position: Vector3i::new(1, 2, 3), name: "name".into(), filtered_name: "filtered".into(), settings, structure_type: StructureBlockType::Load, redstone_save_mode: StructureRedstoneSaveMode::SavesToMemory, powered: true, waterlogged: true, ..Default::default() };
    let v554 = roundtrip(&update, 554); assert!(v554.waterlogged); assert!(v554.filtered_name.is_empty());
    assert_eq!(roundtrip(&update, 776).filtered_name, "filtered");
}
