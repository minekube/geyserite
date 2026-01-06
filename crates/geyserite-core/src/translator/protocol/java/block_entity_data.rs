//! Java block entity data translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaBlockEntityDataTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaBlockEntityDataTranslator.java
//!
//! This translator handles block entity data updates from the Java server.
//! Block entities store extra data for blocks like signs, chests, command blocks, etc.

use crate::session::GeyserSession;
use crate::translator::level::block::{
    BlockEntityNbtBuilder, BlockEntityType, get_block_entity_translator,
};
use crate::translator::PacketTranslator;

/// Java block entity data packet
#[derive(Debug, Clone)]
pub struct ClientboundBlockEntityDataPacket {
    /// Block position X
    pub x: i32,
    /// Block position Y
    pub y: i32,
    /// Block position Z
    pub z: i32,
    /// Block entity type ID
    pub block_entity_type: u8,
    /// NBT data (optional)
    pub nbt: Option<nbtx::Value>,
}

/// Translator for Java block entity data packets
pub struct JavaBlockEntityDataTranslator;

impl PacketTranslator<ClientboundBlockEntityDataPacket> for JavaBlockEntityDataTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundBlockEntityDataPacket) {
        // Get the block entity type
        let block_entity_type = match BlockEntityType::from_id(packet.block_entity_type) {
            Some(t) => t,
            None => {
                tracing::debug!(
                    "Unknown block entity type {} at ({}, {}, {})",
                    packet.block_entity_type,
                    packet.x,
                    packet.y,
                    packet.z
                );
                return;
            }
        };

        tracing::trace!(
            "Block entity data at ({}, {}, {}): {:?}",
            packet.x,
            packet.y,
            packet.z,
            block_entity_type
        );

        // Get the translator for this block entity type
        let translator = get_block_entity_translator(block_entity_type);

        // Get the current block state at this position from chunk cache
        let block_state = {
            let chunk_cache = session.chunk_cache().read();
            chunk_cache.get_block_at(packet.x, packet.y, packet.z)
        };

        // Build the Bedrock block entity NBT
        let mut builder = BlockEntityNbtBuilder::new(
            block_entity_type,
            packet.x,
            packet.y,
            packet.z,
        );

        // Let the translator add type-specific fields
        translator.translate_tag(packet.nbt.as_ref(), block_state, &mut builder);

        // Send the block entity data to the Bedrock client
        send_block_entity_data(session, &builder);

        // Handle special cases

        // Command block: Open UI if player is in creative with sufficient permissions
        if block_entity_type == BlockEntityType::CommandBlock {
            handle_command_block(session, &packet);
        }

        // Structure block: Handle structure loading
        if block_entity_type == BlockEntityType::StructureBlock {
            handle_structure_block(session, &packet);
        }

        // Custom skulls
        if block_entity_type == BlockEntityType::Skull {
            handle_custom_skull(session, &packet, block_state);
        }
    }
}

/// Send block entity data packet to Bedrock client
fn send_block_entity_data(session: &GeyserSession, builder: &BlockEntityNbtBuilder) {
    use bedrockrs_proto::v786::packets::BlockActorDataPacket;
    use bedrockrs_proto::v786::types::NetworkBlockPosition;
    use bedrockrs_proto::v786::GamePackets;
    use std::collections::HashMap;

    // Build the NBT compound
    let mut nbt_data: HashMap<String, nbtx::Value> = HashMap::new();

    // Add base fields
    nbt_data.insert("id".to_string(), nbtx::Value::String(builder.id.clone()));
    nbt_data.insert("x".to_string(), nbtx::Value::Int(builder.x));
    nbt_data.insert("y".to_string(), nbtx::Value::Int(builder.y));
    nbt_data.insert("z".to_string(), nbtx::Value::Int(builder.z));

    // Add translator-specific fields
    for (name, value) in &builder.fields {
        let nbt_value = convert_nbt_value(value);
        nbt_data.insert(name.clone(), nbt_value);
    }

    let compound = nbtx::Value::Compound(nbt_data);

    let packet = BlockActorDataPacket {
        block_position: NetworkBlockPosition {
            x: builder.x,
            y: builder.y as u32,
            z: builder.z,
        },
        actor_data_tags: compound,
    };

    session.queue_upstream_packet(GamePackets::BlockActorData(packet));
}

/// Convert our NbtValue to nbtx::Value
fn convert_nbt_value(value: &crate::translator::level::block::NbtValue) -> nbtx::Value {
    use crate::translator::level::block::NbtValue;

    match value {
        NbtValue::Byte(v) => nbtx::Value::Byte(*v),
        NbtValue::Short(v) => nbtx::Value::Short(*v),
        NbtValue::Int(v) => nbtx::Value::Int(*v),
        NbtValue::Long(v) => nbtx::Value::Long(*v),
        NbtValue::Float(v) => nbtx::Value::Float(*v),
        NbtValue::Double(v) => nbtx::Value::Double(*v),
        NbtValue::String(v) => nbtx::Value::String(v.clone()),
        NbtValue::ByteArray(v) => {
            // Convert Vec<i8> to Vec<u8>
            let bytes: Vec<u8> = v.iter().map(|&b| b as u8).collect();
            nbtx::Value::ByteArray(bytes)
        }
        NbtValue::IntArray(v) => nbtx::Value::IntArray(v.clone()),
        NbtValue::LongArray(v) => nbtx::Value::LongArray(v.clone()),
        NbtValue::List(items) => {
            let converted: Vec<_> = items.iter().map(convert_nbt_value).collect();
            nbtx::Value::List(converted)
        }
        NbtValue::Compound(fields) => {
            let converted: std::collections::HashMap<String, nbtx::Value> = fields
                .iter()
                .map(|(k, v)| (k.clone(), convert_nbt_value(v)))
                .collect();
            nbtx::Value::Compound(converted)
        }
    }
}

/// Handle command block special case
///
/// Opens the command block UI if the player is in creative mode with OP level >= 2
/// and the NBT has sufficient data.
///
/// Based on Java's condition check:
/// `session.getOpPermissionLevel() >= 2 && session.getGameMode() == GameMode.CREATIVE && packet.getNbt().size() > 5`
fn handle_command_block(session: &GeyserSession, packet: &ClientboundBlockEntityDataPacket) {
    use bedrockrs_proto::v786::enums::{ContainerID, ContainerType};
    use bedrockrs_proto::v786::packets::ContainerOpenPacket;
    use bedrockrs_proto::v786::types::{ActorUniqueID, NetworkBlockPosition};
    use bedrockrs_proto::v786::GamePackets;

    // Check if player is in creative mode (game mode 1)
    let game_mode = session.game_mode();
    if game_mode != 1 {
        return;
    }

    // Check if player has sufficient OP level (>= 2)
    let op_level = session.op_permission_level();
    if op_level < 2 {
        return;
    }

    // Check if NBT has sufficient data (more than 5 entries usually means it's been set up)
    if let Some(ref nbt) = packet.nbt {
        if let nbtx::Value::Compound(map) = nbt {
            if map.len() <= 5 {
                return;
            }
        } else {
            return;
        }
    } else {
        return;
    }

    tracing::debug!(
        "Opening command block UI at ({}, {}, {})",
        packet.x,
        packet.y,
        packet.z
    );

    // Send ContainerOpenPacket to open the command block UI
    let open_packet = ContainerOpenPacket {
        container_id: ContainerID::First, // Command block uses container ID 1
        container_type: ContainerType::CommandBlock,
        position: NetworkBlockPosition {
            x: packet.x,
            y: packet.y as u32,
            z: packet.z,
        },
        target_actor_id: ActorUniqueID(u64::MAX), // -1 as unsigned = not an entity container
    };

    session.queue_upstream_packet(GamePackets::ContainerOpen(open_packet));
}

/// Handle structure block special case
///
/// When the Java server sends structure block data in LOAD mode, we need to:
/// 1. Read mode, mirror, rotation, name, sizeX/Y/Z from NBT
/// 2. Calculate offset based on rotation/mirror
/// 3. Send structure data to Bedrock client
///
/// This allows the Bedrock client to properly show the structure bounds.
fn handle_structure_block(session: &GeyserSession, packet: &ClientboundBlockEntityDataPacket) {
    use bedrockrs_proto::v786::enums::{Mirror, Rotation, StructureTemplateResponseType};
    use bedrockrs_proto::v786::packets::StructureDataResponsePacket;
    use bedrockrs_proto::v786::GamePackets;
    use std::collections::HashMap;

    // Must be in creative mode
    if session.game_mode() != 1 {
        return;
    }

    // Check if this position matches our cached structure block
    let pos = (packet.x, packet.y, packet.z);
    {
        let cache = session.structure_block_cache().read();
        if cache.current_structure_block() != Some(pos) {
            return;
        }
    }

    // Must have NBT with sufficient data
    let nbt = match &packet.nbt {
        Some(n) => n,
        None => return,
    };

    let map = match nbt {
        nbtx::Value::Compound(m) if m.len() > 5 => m,
        _ => return,
    };

    // Check if in LOAD mode
    let mode = match map.get("mode") {
        Some(nbtx::Value::String(s)) => s.as_str(),
        _ => return,
    };

    if !mode.eq_ignore_ascii_case("LOAD") {
        return;
    }

    // Extract structure properties
    let mirror_str = match map.get("mirror") {
        Some(nbtx::Value::String(s)) => s.as_str(),
        _ => "NONE",
    };

    let rotation_str = match map.get("rotation") {
        Some(nbtx::Value::String(s)) => s.as_str(),
        _ => "NONE",
    };

    let name = match map.get("name") {
        Some(nbtx::Value::String(s)) => s.clone(),
        _ => return,
    };

    let size_x = match map.get("sizeX") {
        Some(nbtx::Value::Int(v)) => *v,
        _ => 0,
    };
    let size_y = match map.get("sizeY") {
        Some(nbtx::Value::Int(v)) => *v,
        _ => 0,
    };
    let size_z = match map.get("sizeZ") {
        Some(nbtx::Value::Int(v)) => *v,
        _ => 0,
    };

    // Clear the cached structure block
    {
        let mut cache = session.structure_block_cache().write();
        cache.set_current_structure_block(None);
    }

    // If size is zero, send empty structure data
    if size_x == 0 && size_y == 0 && size_z == 0 {
        send_empty_structure_data(session);
        return;
    }

    // Convert mirror to Bedrock type
    let bedrock_mirror = match mirror_str {
        "FRONT_BACK" => Mirror::X,
        "LEFT_RIGHT" => Mirror::Z,
        _ => Mirror::None,
    };

    // Convert rotation to Bedrock type
    let bedrock_rotation = match rotation_str {
        "CLOCKWISE_90" => Rotation::Rotate90,
        "CLOCKWISE_180" => Rotation::Rotate180,
        "COUNTERCLOCKWISE_90" => Rotation::Rotate270,
        _ => Rotation::None,
    };

    // Calculate offset based on rotation and mirror
    let offset = calculate_structure_offset(bedrock_rotation, bedrock_mirror, size_x, size_z);

    // Store offset and name in cache
    {
        let mut cache = session.structure_block_cache().write();
        cache.set_bedrock_offset(Some(offset));
        cache.set_current_structure_name(Some(name.clone()));
    }

    // Send structure data response
    send_structure_data(session, (size_x.abs(), size_y, size_z.abs()), &name);

    tracing::debug!(
        "Sent structure block data: name={}, size=({}, {}, {}), offset=({}, {}, {})",
        name,
        size_x,
        size_y,
        size_z,
        offset.0,
        offset.1,
        offset.2
    );
}

/// Calculate the structure offset based on rotation and mirror
///
/// Based on Java's StructureBlockUtils.calculateOffset()
fn calculate_structure_offset(
    rotation: bedrockrs_proto::v786::enums::Rotation,
    mirror: bedrockrs_proto::v786::enums::Mirror,
    size_x: i32,
    size_z: i32,
) -> (i32, i32, i32) {
    use bedrockrs_proto::v786::enums::{Mirror, Rotation};

    let mut new_offset_x = 0;
    let mut new_offset_z = 0;

    match rotation {
        Rotation::Rotate90 => match mirror {
            Mirror::None => {
                new_offset_x -= size_z - 1;
            }
            Mirror::X => {
                new_offset_z -= size_x - 1;
                new_offset_x -= size_z - 1;
            }
            _ => {}
        },
        Rotation::Rotate180 => match mirror {
            Mirror::None => {
                new_offset_x -= size_x - 1;
                new_offset_z -= size_z - 1;
            }
            Mirror::Z => {
                new_offset_x -= size_x - 1;
            }
            Mirror::X => {
                new_offset_z -= size_z - 1;
            }
            _ => {}
        },
        Rotation::Rotate270 => match mirror {
            Mirror::None => {
                new_offset_z -= size_x - 1;
            }
            Mirror::Z => {
                new_offset_z -= size_x - 1;
                new_offset_x -= size_z - 1;
            }
            _ => {}
        },
        Rotation::None => match mirror {
            Mirror::Z => {
                new_offset_z -= size_z - 1;
            }
            Mirror::X => {
                new_offset_x -= size_x - 1;
            }
            _ => {}
        },
        Rotation::Total => {} // Not used
    }

    (new_offset_x, 0, new_offset_z)
}

/// Send empty structure data to the client
fn send_empty_structure_data(session: &GeyserSession) {
    use bedrockrs_proto::v786::enums::StructureTemplateResponseType;
    use bedrockrs_proto::v786::packets::StructureDataResponsePacket;
    use bedrockrs_proto::v786::GamePackets;

    let response = StructureDataResponsePacket {
        structure_name: String::new(),
        structure_nbt: None,
        response_type: StructureTemplateResponseType::Query,
    };

    session.queue_upstream_packet(GamePackets::StructureDataResponse(response));
}

/// Send structure data to the client
fn send_structure_data(session: &GeyserSession, size: (i32, i32, i32), name: &str) {
    use bedrockrs_proto::v786::enums::StructureTemplateResponseType;
    use bedrockrs_proto::v786::packets::StructureDataResponsePacket;
    use bedrockrs_proto::v786::GamePackets;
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

    let response = StructureDataResponsePacket {
        structure_name: name.to_string(),
        structure_nbt: Some(nbtx::Value::Compound(nbt_data)),
        response_type: StructureTemplateResponseType::Query,
    };

    session.queue_upstream_packet(GamePackets::StructureDataResponse(response));
}

/// Handle custom skull special case
///
/// When the Java server sends a skull with a custom profile, we need to:
/// 1. Check if custom skulls are enabled in preferences
/// 2. Extract the profile data from NBT
/// 3. Resolve the skin texture (may be async if username lookup needed)
/// 4. Send UpdateBlockPacket with custom skull block definition
///
/// Based on Java's SkullBlockEntityTranslator.translateSkull()
fn handle_custom_skull(
    session: &GeyserSession,
    packet: &ClientboundBlockEntityDataPacket,
    _block_state: i32,
) {
    // Check if custom skulls are enabled in preferences
    {
        let preferences = session.preferences_cache().read();
        if !preferences.show_custom_skulls() {
            return;
        }
    }

    // Must have NBT with profile data
    let nbt = match &packet.nbt {
        Some(n) => n,
        None => return,
    };

    let map = match nbt {
        nbtx::Value::Compound(m) => m,
        _ => return,
    };

    // Check for profile compound
    let profile = match map.get("profile") {
        Some(nbtx::Value::Compound(p)) => p,
        _ => return,
    };

    // Extract profile data for skin resolution
    // Profile can contain: id (UUID), name, and properties (with textures)
    let _uuid = profile.get("id").and_then(|v| {
        if let nbtx::Value::IntArray(arr) = v {
            // UUID is stored as int array [msb-hi, msb-lo, lsb-hi, lsb-lo]
            if arr.len() == 4 {
                let msb = ((arr[0] as i64) << 32) | ((arr[1] as i64) & 0xFFFFFFFF);
                let lsb = ((arr[2] as i64) << 32) | ((arr[3] as i64) & 0xFFFFFFFF);
                Some((msb as u64, lsb as u64))
            } else {
                None
            }
        } else {
            None
        }
    });

    let _name = profile.get("name").and_then(|v| {
        if let nbtx::Value::String(s) = v {
            Some(s.clone())
        } else {
            None
        }
    });

    // Extract texture properties if available
    let _textures = profile.get("properties").and_then(|v| {
        if let nbtx::Value::List(list) = v {
            for item in list {
                if let nbtx::Value::Compound(prop) = item {
                    if let Some(nbtx::Value::String(name)) = prop.get("name") {
                        if name == "textures" {
                            if let Some(nbtx::Value::String(value)) = prop.get("value") {
                                return Some(value.clone());
                            }
                        }
                    }
                }
            }
            None
        } else {
            None
        }
    });

    // TODO: Full skull cache implementation would:
    // 1. Look up or resolve the skin texture
    // 2. Add skull to SkullCache
    // 3. Get custom block definition from skull cache
    // 4. Send UpdateBlockPacket with custom block
    //
    // For now, we log that we detected a custom skull for future implementation
    tracing::trace!(
        "Custom skull detected at ({}, {}, {}), profile present - full skin resolution not yet implemented",
        packet.x,
        packet.y,
        packet.z
    );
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundBlockEntityDataPacket {
            x: 100,
            y: 64,
            z: -50,
            block_entity_type: 1, // Chest
            nbt: None,
        };

        assert_eq!(packet.x, 100);
        assert_eq!(packet.y, 64);
        assert_eq!(packet.z, -50);
        assert_eq!(packet.block_entity_type, 1);
    }

    #[test]
    fn test_block_entity_types() {
        assert!(BlockEntityType::from_id(0).is_some());
        assert!(BlockEntityType::from_id(1).is_some());
        assert!(BlockEntityType::from_id(23).is_some()); // Command block
    }
}
