//! Java block entity data translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaBlockEntityDataTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaBlockEntityDataTranslator.java
//!
//! This translator handles block entity data updates from the Java server.
//! Block entities store extra data for blocks like signs, chests, command blocks, etc.

use bedrock_protocol_rs::packet::UpdateBlockPacket;
use nbtx::Value;

use crate::level::block::types::BlockState;
use crate::session::GeyserSession;
use crate::translator::level::block::entity::{
    bedrock_mirror, bedrock_rotation, block_entity_tag, calculate_offset, translate_skull,
    BlockEntityType,
};
use crate::translator::PacketTranslator;
use crate::util::block_entity_utils::update_block_entity;
use crate::util::nbt_map::{as_compound, Compound, NbtMapExt};

// Re-export protocol packet for java_handler
pub use geyserite_protocol_java::packets::ClientboundBlockEntityDataPacket;

/// Translator for Java block entity data packets
pub struct JavaBlockEntityDataTranslator;

impl PacketTranslator<ClientboundBlockEntityDataPacket> for JavaBlockEntityDataTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundBlockEntityDataPacket) {
        let x = packet.position.x;
        let y = packet.position.y;
        let z = packet.position.z;

        let Some(block_entity_type) = BlockEntityType::from_id(packet.block_entity_type) else {
            return;
        };
        let nbt = packet.nbt.as_ref().and_then(as_compound);
        // The state makes up for some inconsistencies between Java block states and Bedrock block
        // entity data
        let block_state = session.chunk_cache().read().get_block_at(x, y, z);
        let state = BlockState::from_java_id(block_state);
        let Some(tag) = block_entity_tag(session, block_entity_type, (x, y, z), nbt, state) else {
            return;
        };
        update_block_entity(session, &Value::Compound(tag), (x, y, z));

        let Some(nbt) = nbt else { return };
        match block_entity_type {
            BlockEntityType::DecoratedPot => handle_decorated_pot(session, (x, y, z), nbt),
            BlockEntityType::CommandBlock => handle_command_block(session, (x, y, z), nbt),
            BlockEntityType::StructureBlock => handle_structure_block(session, (x, y, z), nbt),
            BlockEntityType::Skull => {
                if let Some(block) = translate_skull(session, nbt, (x, y, z), state) {
                    session.send_packet(&UpdateBlockPacket::new(x, y, z, block));
                }
            }
            _ => {}
        }
    }
}

/// Keeps the sherds for when the pot wobbles
fn handle_decorated_pot(session: &GeyserSession, position: (i32, i32, i32), nbt: &Compound) {
    let sherds = nbt.list("sherds").iter().filter_map(|sherd| match sherd {
        Value::String(sherd) => Some(sherd.clone()),
        _ => None,
    });
    session.block_entity_cache().write().set_decorated_pot_sherds(&position, sherds.collect());
}

/// Opens the command block, because the server only sends it to players who can use it
fn handle_command_block(session: &GeyserSession, (x, y, z): (i32, i32, i32), nbt: &Compound) {
    use bedrock_protocol_rs::packet::{ContainerOpenPacket, ContainerType};

    if session.op_permission_level() < 2 || session.game_mode() != 1 || nbt.len() <= 5 {
        return;
    }
    session.send_packet(&ContainerOpenPacket {
        id: 1,
        container_type: ContainerType::CommandBlock,
        block_position_x: x,
        block_position_y: y,
        block_position_z: z,
        unique_entity_id: -1,
    });
}

/// When a Java client is trying to load a structure, it expects the server to send it the size of
/// the structure. We can pass that through to Bedrock, so we're properly selecting the area.
fn handle_structure_block(session: &GeyserSession, position: (i32, i32, i32), nbt: &Compound) {
    if session.game_mode() != 1
        || session.structure_block_cache().read().current_structure_block() != Some(position)
        || nbt.len() <= 5
        || !nbt.string("mode").eq_ignore_ascii_case("LOAD")
    {
        return;
    }
    session.structure_block_cache().write().set_current_structure_block(None);

    let size = (nbt.int("sizeX"), nbt.int("sizeY"), nbt.int("sizeZ"));
    if size == (0, 0, 0) {
        send_empty_structure_data(session);
        return;
    }
    let mirror = bedrock_mirror(nbt.string("mirror"));
    let rotation = bedrock_rotation(nbt.string("rotation"));
    let offset = calculate_offset(rotation, mirror, size.0, size.2);
    let name = nbt.string("name");
    {
        let mut cache = session.structure_block_cache().write();
        cache.set_bedrock_offset(Some(offset));
        cache.set_current_structure_name(Some(name.to_string()));
    }
    send_structure_data(session, size, name);
}

/// Send empty structure data to the client
fn send_empty_structure_data(session: &GeyserSession) {
    use bedrock_protocol_rs::packet::{StructureTemplateDataResponsePacket, StructureTemplateResponseType};

    let response = StructureTemplateDataResponsePacket {
        name: String::new(),
        save: false,
        tag: Vec::new(),
        response_type: StructureTemplateResponseType::Query,
    };

    session.send_packet(&response);
}

/// Send structure data to the client
fn send_structure_data(session: &GeyserSession, size: (i32, i32, i32), name: &str) {
    use bedrock_protocol_rs::packet::{StructureTemplateDataResponsePacket, StructureTemplateResponseType};
    use std::collections::HashMap;

    // Build NBT data similar to Java's EMPTY_STRUCTURE_DATA but with size
    let mut structure = HashMap::new();
    structure.insert("block_indices".to_string(), nbtx::Value::List(vec![
        nbtx::Value::List(vec![]),
        nbtx::Value::List(vec![]),
    ]));
    structure.insert("entities".to_string(), nbtx::Value::List(vec![]));
    structure.insert("palette".to_string(), nbtx::Value::Compound(HashMap::new()));

    let mut nbt_data = HashMap::new();
    nbt_data.insert("format_version".to_string(), nbtx::Value::Int(1));
    nbt_data.insert("structure".to_string(), nbtx::Value::Compound(structure));
    nbt_data.insert("structure_world_origin".to_string(), nbtx::Value::List(vec![
        nbtx::Value::Int(0),
        nbtx::Value::Int(0),
        nbtx::Value::Int(0),
    ]));
    // Bedrock doesn't like negative sizes
    nbt_data.insert("size".to_string(), nbtx::Value::List(vec![
        nbtx::Value::Int(size.0.abs()),
        nbtx::Value::Int(size.1),
        nbtx::Value::Int(size.2.abs()),
    ]));

    // Serialize NBT to bytes (network format for Bedrock)
    let compound = nbtx::Value::Compound(nbt_data);
    let nbt_bytes = match nbtx::to_net_bytes(&compound) {
        Ok(bytes) => bytes,
        Err(e) => {
            tracing::error!("Failed to serialize structure NBT: {}", e);
            return;
        }
    };

    let response = StructureTemplateDataResponsePacket {
        name: name.to_string(),
        save: true,
        tag: nbt_bytes,
        response_type: StructureTemplateResponseType::Query,
    };

    session.send_packet(&response);
}

impl JavaBlockEntityDataTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaBlockEntityDataTranslator {
    fn default() -> Self {
        Self::new()
    }
}
