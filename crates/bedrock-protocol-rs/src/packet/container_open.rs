//! Container open packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ContainerOpenPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ContainerOpenPacket.java
//!
//! Serializer: org/cloudburstmc/protocol/bedrock/codec/v291/serializer/ContainerOpenSerializer_v291.java
//!
//! Packet ID: 46
//!
//! Tier 2 packet: Requires manual implementation for BlockPos serialization
//! (y uses unsigned VarInt, different from standard BlockPos).

use bytes::{Bytes, BytesMut};

use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Container types for inventory windows
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/inventory/ContainerType.java
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[repr(i8)]
pub enum ContainerType {
    None = -9,
    Inventory = -1,
    #[default]
    Container = 0,
    Workbench = 1,
    Furnace = 2,
    Enchantment = 3,
    BrewingStand = 4,
    Anvil = 5,
    Dispenser = 6,
    Dropper = 7,
    Hopper = 8,
    Cauldron = 9,
    MinecartChest = 10,
    MinecartHopper = 11,
    Horse = 12,
    Beacon = 13,
    StructureEditor = 14,
    Trade = 15,
    CommandBlock = 16,
    Jukebox = 17,
    Armor = 18,
    Hand = 19,
    CompoundCreator = 20,
    ElementConstructor = 21,
    MaterialReducer = 22,
    LabTable = 23,
    Loom = 24,
    Lectern = 25,
    Grindstone = 26,
    BlastFurnace = 27,
    Smoker = 28,
    Stonecutter = 29,
    Cartography = 30,
    Hud = 31,
    JigsawEditor = 32,
    SmithingTable = 33,
    ChestBoat = 34,
    /// @since v630
    DecoratedPot = 35,
    /// @since v630
    Crafter = 36,
}

impl ContainerType {
    /// Get the numeric ID of this container type
    pub fn id(&self) -> i8 {
        *self as i8
    }

    /// Create a ContainerType from its numeric ID
    pub fn from_id(id: i8) -> Option<Self> {
        match id {
            -9 => Some(Self::None),
            -1 => Some(Self::Inventory),
            0 => Some(Self::Container),
            1 => Some(Self::Workbench),
            2 => Some(Self::Furnace),
            3 => Some(Self::Enchantment),
            4 => Some(Self::BrewingStand),
            5 => Some(Self::Anvil),
            6 => Some(Self::Dispenser),
            7 => Some(Self::Dropper),
            8 => Some(Self::Hopper),
            9 => Some(Self::Cauldron),
            10 => Some(Self::MinecartChest),
            11 => Some(Self::MinecartHopper),
            12 => Some(Self::Horse),
            13 => Some(Self::Beacon),
            14 => Some(Self::StructureEditor),
            15 => Some(Self::Trade),
            16 => Some(Self::CommandBlock),
            17 => Some(Self::Jukebox),
            18 => Some(Self::Armor),
            19 => Some(Self::Hand),
            20 => Some(Self::CompoundCreator),
            21 => Some(Self::ElementConstructor),
            22 => Some(Self::MaterialReducer),
            23 => Some(Self::LabTable),
            24 => Some(Self::Loom),
            25 => Some(Self::Lectern),
            26 => Some(Self::Grindstone),
            27 => Some(Self::BlastFurnace),
            28 => Some(Self::Smoker),
            29 => Some(Self::Stonecutter),
            30 => Some(Self::Cartography),
            31 => Some(Self::Hud),
            32 => Some(Self::JigsawEditor),
            33 => Some(Self::SmithingTable),
            34 => Some(Self::ChestBoat),
            35 => Some(Self::DecoratedPot),
            36 => Some(Self::Crafter),
            _ => None,
        }
    }
}

/// Packet ID: 46
///
/// Sent to open a container/inventory window on the client.
///
/// ## Fields
/// - `id`: Container window ID (unique per open container)
/// - `container_type`: Type of container being opened
/// - `block_position`: Position of the block (for block entities like chests)
/// - `unique_entity_id`: Entity ID (for entity inventories like horses, -1 for blocks)
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/ContainerOpenPacket.java
#[derive(Debug, Clone, Default)]
pub struct ContainerOpenPacket {
    /// Container window ID
    pub id: i8,

    /// Type of container being opened
    pub container_type: ContainerType,

    /// Block position (for block entities)
    pub block_position_x: i32,
    pub block_position_y: i32,
    pub block_position_z: i32,

    /// Unique entity ID (-1 for block containers)
    pub unique_entity_id: i64,
}

impl ContainerOpenPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 46;

    /// Create a new container open packet for a block container
    pub fn for_block(id: i8, container_type: ContainerType, x: i32, y: i32, z: i32) -> Self {
        Self {
            id,
            container_type,
            block_position_x: x,
            block_position_y: y,
            block_position_z: z,
            unique_entity_id: -1,
        }
    }

    /// Create a new container open packet for an entity container
    pub fn for_entity(id: i8, container_type: ContainerType, unique_entity_id: i64) -> Self {
        Self {
            id,
            container_type,
            block_position_x: 0,
            block_position_y: 0,
            block_position_z: 0,
            unique_entity_id,
        }
    }
}

impl BedrockPacket for ContainerOpenPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::ContainerOpen
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl VersionedPacket for ContainerOpenPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        // Container window ID (byte)
        buf.write_i8(self.id);

        // Container type (byte)
        buf.write_i8(self.container_type.id());

        // Block position (x: signed VarInt, y: unsigned VarInt, z: signed VarInt)
        buf.write_var_int(self.block_position_x);
        buf.write_unsigned_var_int(self.block_position_y as u32);
        buf.write_var_int(self.block_position_z);

        // Unique entity ID (signed VarLong)
        buf.write_var_long(self.unique_entity_id);

        Ok(())
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        // Container window ID (byte)
        let id = buf.read_i8()?;

        // Container type (byte)
        let type_id = buf.read_i8()?;
        let container_type = ContainerType::from_id(type_id)
            .ok_or_else(|| ProtocolError::DeserializeError(format!("Unknown container type: {type_id}")))?;

        // Block position (x: signed VarInt, y: unsigned VarInt, z: signed VarInt)
        let block_position_x = buf.read_var_int()?;
        let block_position_y = buf.read_unsigned_var_int()? as i32;
        let block_position_z = buf.read_var_int()?;

        // Unique entity ID (signed VarLong)
        let unique_entity_id = buf.read_var_long()?;

        Ok(Self {
            id,
            container_type,
            block_position_x,
            block_position_y,
            block_position_z,
            unique_entity_id,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip_block_container() {
        let original = ContainerOpenPacket::for_block(1, ContainerType::Container, 100, 64, -200);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ContainerOpenPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.id, 1);
        assert_eq!(decoded.container_type, ContainerType::Container);
        assert_eq!(decoded.block_position_x, 100);
        assert_eq!(decoded.block_position_y, 64);
        assert_eq!(decoded.block_position_z, -200);
        assert_eq!(decoded.unique_entity_id, -1);
    }

    #[test]
    fn test_roundtrip_entity_container() {
        let original = ContainerOpenPacket::for_entity(5, ContainerType::Horse, 12345);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ContainerOpenPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.id, 5);
        assert_eq!(decoded.container_type, ContainerType::Horse);
        assert_eq!(decoded.unique_entity_id, 12345);
    }

    #[test]
    fn test_container_types() {
        let types = [
            ContainerType::None,
            ContainerType::Inventory,
            ContainerType::Workbench,
            ContainerType::Furnace,
            ContainerType::BrewingStand,
            ContainerType::Crafter,
        ];

        for container_type in types {
            let original = ContainerOpenPacket::for_block(1, container_type, 0, 0, 0);

            let mut buf = BytesMut::new();
            original.serialize(&mut buf, 291).unwrap();

            let mut read_buf = buf.freeze();
            let decoded = ContainerOpenPacket::deserialize(&mut read_buf, 291).unwrap();

            assert_eq!(decoded.container_type, container_type);
        }
    }
}
