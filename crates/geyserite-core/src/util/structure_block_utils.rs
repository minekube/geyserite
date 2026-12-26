//! Structure blocks
//!
//! Ported from: org/geysermc/geyser/util/StructureBlockUtils.java

use bedrock_protocol_rs::packet::{
    StructureTemplateDataResponsePacket, StructureTemplateResponseType,
};
use bedrock_protocol_rs::types::{
    StructureMirror as Mirror, StructureRotation as Rotation, StructureSettings, Vector3i,
};
use geyserite_protocol_java::packets::serverbound::{
    JavaStructureMirror, JavaStructureRotation, ServerboundSetStructureBlockPacket,
    UpdateStructureBlockAction, UpdateStructureBlockMode,
};
use nbtx::{FieldType, Value};

use crate::session::GeyserSession;
use crate::util::nbt_map::Compound;

/// Says that there is no such structure
pub fn send_empty_structure_data(session: &GeyserSession) {
    session.send_packet(&StructureTemplateDataResponsePacket {
        response_type: StructureTemplateResponseType::Query,
        ..Default::default()
    });
}

/// Tells the size of a structure, which is all that Bedrock needs to show its bounds
pub fn send_structure_data(session: &GeyserSession, size: Vector3i, name: &str) {
    let list = |values: [i32; 3]| Value::List(values.map(Value::Int).to_vec());
    let structure = Compound::from([
        ("block_indices".to_string(), Value::List(vec![Value::List(vec![]), Value::List(vec![])])),
        ("entities".to_string(), Value::EmptyList(FieldType::Compound)),
        ("palette".to_string(), Value::Compound(Compound::new())),
    ]);
    let tag = Value::Compound(Compound::from([
        ("format_version".to_string(), Value::Int(1)),
        ("structure".to_string(), Value::Compound(structure)),
        ("structure_world_origin".to_string(), list([0, 0, 0])),
        // Bedrock does not like negative sizes here
        ("size".to_string(), list([size.x.abs(), size.y, size.z.abs()])),
    ]));
    match nbtx::to_net_bytes(&tag) {
        Ok(tag) => {
            session.send_packet(&StructureTemplateDataResponsePacket {
                name: name.to_string(),
                save: true,
                tag,
                response_type: StructureTemplateResponseType::Query,
            });
        }
        Err(error) => tracing::error!("Failed to encode the size of a structure: {error}"),
    }
}

/// How far Bedrock moves the structure when it is mirrored or rotated
pub fn calculate_offset(
    rotation: Rotation,
    mirror: Mirror,
    size_x: i32,
    size_z: i32,
) -> (i32, i32, i32) {
    let (x, z) = (1 - size_x, 1 - size_z);
    match (rotation, mirror) {
        (Rotation::None, Mirror::Z) => (0, 0, z),
        (Rotation::None, Mirror::X) => (x, 0, 0),
        (Rotation::Rotate90, Mirror::None) => (z, 0, 0),
        (Rotation::Rotate90, Mirror::X) => (z, 0, x),
        (Rotation::Rotate180, Mirror::None) => (x, 0, z),
        (Rotation::Rotate180, Mirror::Z) => (x, 0, 0),
        (Rotation::Rotate180, Mirror::X) => (0, 0, z),
        (Rotation::Rotate270, Mirror::None) => (0, 0, x),
        (Rotation::Rotate270, Mirror::Z) => (z, 0, x),
        _ => (0, 0, 0),
    }
}

/// Changes, loads or saves the structure block on the server
#[allow(clippy::too_many_arguments)]
pub fn send_java_structure_packet(
    session: &GeyserSession,
    position: Vector3i,
    mode: UpdateStructureBlockMode,
    action: UpdateStructureBlockAction,
    settings: &StructureSettings,
    show_bounding_box: bool,
    name: String,
) {
    let mirror = match settings.mirror {
        Mirror::X => JavaStructureMirror::FrontBack,
        Mirror::Z => JavaStructureMirror::LeftRight,
        Mirror::None | Mirror::Xz => JavaStructureMirror::None,
    };
    let rotation = match settings.rotation {
        Rotation::Rotate90 => JavaStructureRotation::Clockwise90,
        Rotation::Rotate180 => JavaStructureRotation::Clockwise180,
        Rotation::Rotate270 => JavaStructureRotation::Counterclockwise90,
        Rotation::None => JavaStructureRotation::None,
    };
    let Vector3i { x: size_x, y: size_y, z: size_z } = settings.size;
    let offset = settings.offset;
    let (x, y, z) = session.structure_block_cache().read().bedrock_offset().unwrap_or_default();
    let packet = ServerboundSetStructureBlockPacket {
        x: position.x,
        y: position.y,
        z: position.z,
        action,
        mode,
        name,
        offset_x: (offset.x - x) as i8,
        offset_y: (offset.y - y) as i8,
        offset_z: (offset.z - z) as i8,
        size_x: size_x as u8,
        size_y: size_y as u8,
        size_z: size_z as u8,
        mirror,
        rotation,
        metadata: String::new(),
        integrity: settings.integrity_value,
        seed: settings.integrity_seed.into(),
        ignore_entities: settings.ignoring_entities,
        show_air: false,
        show_bounding_box,
        strict: false,
    };
    session.send_java(ServerboundSetStructureBlockPacket::PACKET_ID, |buf| packet.encode(buf));
}

#[cfg(test)]
#[path = "structure_block_utils_tests.rs"]
mod tests;
