//! What the client and the server get to know about a structure

use std::collections::HashMap;

use bedrock_protocol_rs::packet::{StructureBlockUpdatePacket, StructureTemplateDataRequestPacket};
use bedrock_protocol_rs::types::{
    StructureBlockType, StructureMirror, StructureRotation, StructureTemplateRequestOperation,
};
use geyserite_protocol_java::packets::BlockPos;
use geyserite_protocol_java::packets::ClientboundBlockEntityDataPacket;
use geyserite_protocol_java::registry::MinecraftPacket;

use super::*;
use crate::translator::level::block::entity::BlockEntityType;
use crate::translator::protocol::bedrock::{
    BedrockStructureBlockUpdateTranslator, BedrockStructureTemplateDataRequestTranslator,
};
use crate::translator::protocol::java::JavaBlockEntityDataTranslator;
use crate::translator::PacketTranslator;

fn to_java(session: &GeyserSession) -> Vec<ServerboundSetStructureBlockPacket> {
    std::mem::take(&mut *session.sent_java_packets.lock())
        .into_iter()
        .map(|(_, mut data)| ServerboundSetStructureBlockPacket::deserialize(&mut data).unwrap())
        .collect()
}

/// The names and the sizes that the client got
fn to_bedrock(session: &GeyserSession) -> Vec<(String, Option<Value>)> {
    let packets = session.take_sent::<StructureTemplateDataResponsePacket>().into_iter();
    let size = |tag: Vec<u8>| {
        let Value::Compound(tag) = nbtx::from_net_bytes(&mut std::io::Cursor::new(tag)).unwrap() else {
            panic!("the tag is a compound")
        };
        tag["size"].clone()
    };
    packets.map(|packet| (packet.name, packet.save.then(|| size(packet.tag)))).collect()
}

fn size(x: i32, y: i32, z: i32) -> Option<Value> {
    Some(Value::List(vec![Value::Int(x), Value::Int(y), Value::Int(z)]))
}

fn request(name: &str, size: Vector3i) -> StructureTemplateDataRequestPacket {
    StructureTemplateDataRequestPacket {
        name: name.to_string(),
        position: Vector3i::new(1, 2, 3),
        settings: StructureSettings { size, rotation: StructureRotation::Rotate90, ..Default::default() },
        operation: StructureTemplateRequestOperation::QuerySavedStructure,
    }
}

#[tokio::test]
async fn the_server_is_asked_for_an_unknown_size() {
    let session = GeyserSession::for_test().await;
    session.set_game_mode(1);
    BedrockStructureTemplateDataRequestTranslator.translate(&session, request("a:b", Vector3i::zero()));
    assert!(to_bedrock(&session).is_empty());
    let sent = to_java(&session);
    assert_eq!(sent.len(), 1);
    assert_eq!((sent[0].x, sent[0].y, sent[0].z), (1, 2, 3));
    assert_eq!(sent[0].action, UpdateStructureBlockAction::LoadStructure);
    assert_eq!(sent[0].mode, UpdateStructureBlockMode::Load);
    assert_eq!((sent[0].name.as_str(), sent[0].rotation), ("a:b", JavaStructureRotation::Clockwise90));
    assert!(sent[0].show_bounding_box);

    // The answer
    let state = crate::level::block::java_block::state("structure_block", &[("mode", "load")]);
    session.chunk_cache().write().add_empty_chunk(0, 0);
    session.chunk_cache().write().update_block(1, 2, 3, state.java_id());
    let text = |value: &str| Value::String(value.to_string());
    let nbt = HashMap::from([
        ("name".to_string(), text("a:b")),
        ("mode".to_string(), text("LOAD")),
        ("rotation".to_string(), text("CLOCKWISE_90")),
        ("mirror".to_string(), text("NONE")),
        ("sizeX".to_string(), Value::Int(4)),
        ("sizeY".to_string(), Value::Int(5)),
        ("sizeZ".to_string(), Value::Int(6)),
    ]);
    let answer = ClientboundBlockEntityDataPacket {
        position: BlockPos { x: 1, y: 2, z: 3 },
        block_entity_type: BlockEntityType::StructureBlock as i32,
        nbt: Some(Value::Compound(nbt)),
    };
    JavaBlockEntityDataTranslator.translate(&session, answer);
    assert_eq!(to_bedrock(&session), [("a:b".to_string(), size(4, 5, 6))]);

    // The client knows the size now, and its offset is moved for the server
    BedrockStructureTemplateDataRequestTranslator.translate(&session, request("a:b", Vector3i::new(4, 5, 6)));
    assert_eq!(to_bedrock(&session), [("a:b".to_string(), size(4, 5, 6))]);
    assert!(to_java(&session).is_empty());

    let mut update = StructureBlockUpdatePacket {
        structure_type: StructureBlockType::Load,
        powered: true,
        settings: request("", Vector3i::new(4, 5, 6)).settings,
        ..Default::default()
    };
    update.settings.integrity_seed = -7;
    update.settings.mirror = StructureMirror::Xz;
    BedrockStructureBlockUpdateTranslator.translate(&session, update.clone());
    let sent = to_java(&session);
    assert_eq!((sent[0].offset_x, sent[0].offset_z), (5, 0));
    assert_eq!((sent[0].seed, sent[0].mirror), (-7, JavaStructureMirror::None));
    assert_eq!(sent[0].action, UpdateStructureBlockAction::LoadStructure);

    // Saving forgets the offset
    update.powered = false;
    BedrockStructureBlockUpdateTranslator.translate(&session, update);
    let sent = to_java(&session);
    assert_eq!((sent[0].offset_x, sent[0].action), (0, UpdateStructureBlockAction::UpdateData));
}

#[tokio::test]
async fn a_structure_block_with_a_known_size_needs_no_server() {
    let session = GeyserSession::for_test().await;
    BedrockStructureTemplateDataRequestTranslator.translate(&session, request("a:b", Vector3i::new(-4, 5, 6)));
    assert_eq!(to_bedrock(&session), [("a:b".to_string(), size(4, 5, 6))]);
    assert_eq!(session.structure_block_cache().read().bedrock_offset(), Some((-5, 0, 0)));

    // Another structure has another size
    BedrockStructureTemplateDataRequestTranslator.translate(&session, request("a:c", Vector3i::new(4, 5, 6)));
    let sent = to_java(&session);
    assert_eq!((sent[0].size_x, sent[0].size_y, sent[0].size_z), (4, 5, 6));
}

#[tokio::test]
async fn structures_cannot_be_exported() {
    let session = GeyserSession::for_test().await;
    let export = StructureTemplateDataRequestPacket {
        operation: StructureTemplateRequestOperation::ExportFromSavedMode,
        ..request("a:b", Vector3i::zero())
    };
    BedrockStructureTemplateDataRequestTranslator.translate(&session, export);
    assert_eq!(to_bedrock(&session), [(String::new(), None)]);
    assert!(to_java(&session).is_empty());
}
