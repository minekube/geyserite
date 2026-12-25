//! Sending structure blocks and the size of their structure
//!
//! Ported from: org/geysermc/geyser/util/StructureBlockUtils.java

use bedrock_protocol_rs::packet::{StructureTemplateDataResponsePacket, StructureTemplateResponseType};
use bedrock_protocol_rs::types::{StructureMirror, StructureRotation, StructureSettings, Vector3i};
use geyserite_protocol_java::packets::serverbound::{
    JavaStructureMirror, JavaStructureRotation, ServerboundSetStructureBlockPacket,
    UpdateStructureBlockAction, UpdateStructureBlockMode,
};
use nbtx::Value;

use crate::session::GeyserSession;
use crate::util::nbt_map::Compound;

pub fn send_empty_structure_data(session: &GeyserSession) {
    session.send_packet(&StructureTemplateDataResponsePacket {
        name: String::new(),
        save: false,
        tag: Vec::new(),
        response_type: StructureTemplateResponseType::Query,
    });
}

pub fn send_structure_data(session: &GeyserSession, (x, y, z): (i32, i32, i32), name: &str) {
    let ints = |values: [i32; 3]| Value::List(values.map(Value::Int).to_vec());
    let empty_list = || Value::List(Vec::new());
    let structure = Compound::from([
        ("block_indices".to_string(), Value::List(vec![empty_list(), empty_list()])),
        ("entities".to_string(), empty_list()),
        ("palette".to_string(), Value::Compound(Compound::new())),
    ]);
    let tag = Value::Compound(Compound::from([
        ("format_version".to_string(), Value::Int(1)),
        ("structure".to_string(), Value::Compound(structure)),
        ("structure_world_origin".to_string(), ints([0, 0, 0])),
        // Bedrock does not like negative sizes here
        ("size".to_string(), ints([x.abs(), y, z.abs()])),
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
        Err(error) => tracing::error!("Failed to encode the data of a structure: {error}"),
    }
}

/// Bedrock mirrors and rotates around another point than Java
pub fn calculate_offset(
    rotation: StructureRotation,
    mirror: StructureMirror,
    size_x: i32,
    size_z: i32,
) -> (i32, i32, i32) {
    use StructureMirror as Mirror;
    use StructureRotation as Rotation;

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

pub fn send_java_structure_packet(
    session: &GeyserSession,
    position: Vector3i,
    mode: UpdateStructureBlockMode,
    action: UpdateStructureBlockAction,
    settings: &StructureSettings,
    bounding_box_visible: bool,
    name: String,
) {
    let mirror = match settings.mirror {
        StructureMirror::X => JavaStructureMirror::FrontBack,
        StructureMirror::Z => JavaStructureMirror::LeftRight,
        _ => JavaStructureMirror::None,
    };
    let rotation = match settings.rotation {
        StructureRotation::None => JavaStructureRotation::None,
        StructureRotation::Rotate90 => JavaStructureRotation::Clockwise90,
        StructureRotation::Rotate180 => JavaStructureRotation::Clockwise180,
        StructureRotation::Rotate270 => JavaStructureRotation::Counterclockwise90,
    };
    // The client has what calculate_offset added
    let (x, y, z) = session.structure_block_cache().read().bedrock_offset().unwrap_or_default();
    session.send_java_packet(&ServerboundSetStructureBlockPacket::new(
        position.x,
        position.y,
        position.z,
        action,
        mode,
        name,
        (settings.offset.x - x) as i8,
        (settings.offset.y - y) as i8,
        (settings.offset.z - z) as i8,
        settings.size.x as u8,
        settings.size.y as u8,
        settings.size.z as u8,
        mirror,
        rotation,
        settings.integrity_value,
        i64::from(settings.integrity_seed),
        settings.ignoring_entities,
        bounding_box_visible,
    ));
}

#[cfg(test)]
#[path = "structure_block_utils_tests.rs"]
mod tests;
