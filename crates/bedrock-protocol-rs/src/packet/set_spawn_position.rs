//! Set spawn position packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/SetSpawnPositionPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/SetSpawnPositionPacket.java
//!
//! Packet ID: 43
//!
//! Sent to set the player's spawn position.

use bytes::{Bytes, BytesMut};

use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Spawn type
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum SpawnType {
    #[default]
    Player = 0,
    World = 1,
}

impl From<i32> for SpawnType {
    fn from(value: i32) -> Self {
        match value {
            0 => SpawnType::Player,
            1 => SpawnType::World,
            _ => SpawnType::Player,
        }
    }
}

/// Packet ID: 43
///
/// Sent to set the spawn position.
#[derive(Debug, Clone, Default)]
pub struct SetSpawnPositionPacket {
    /// The type of spawn (player or world)
    pub spawn_type: SpawnType,
    /// Block position X
    pub block_position_x: i32,
    /// Block position Y
    pub block_position_y: i32,
    /// Block position Z
    pub block_position_z: i32,
    /// Dimension ID
    pub dimension_id: i32,
    /// Spawn position X (world spawn)
    pub spawn_position_x: i32,
    /// Spawn position Y (world spawn)
    pub spawn_position_y: i32,
    /// Spawn position Z (world spawn)
    pub spawn_position_z: i32,
}

impl SetSpawnPositionPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 43;

    /// Create a player spawn position packet
    pub fn player_spawn(x: i32, y: i32, z: i32, dimension_id: i32) -> Self {
        Self {
            spawn_type: SpawnType::Player,
            block_position_x: x,
            block_position_y: y,
            block_position_z: z,
            dimension_id,
            spawn_position_x: x,
            spawn_position_y: y,
            spawn_position_z: z,
        }
    }

    /// Create a world spawn position packet
    pub fn world_spawn(x: i32, y: i32, z: i32, dimension_id: i32) -> Self {
        Self {
            spawn_type: SpawnType::World,
            block_position_x: x,
            block_position_y: y,
            block_position_z: z,
            dimension_id,
            spawn_position_x: x,
            spawn_position_y: y,
            spawn_position_z: z,
        }
    }
}

impl BedrockPacket for SetSpawnPositionPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::SetSpawnPosition
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl VersionedPacket for SetSpawnPositionPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        buf.write_var_int(self.spawn_type as i32);
        // Block position: x,z signed VarInt, y unsigned VarInt
        // Matches CloudburstMC helper.writeBlockPosition()
        buf.write_var_int(self.block_position_x);
        buf.write_unsigned_var_int(self.block_position_y as u32);
        buf.write_var_int(self.block_position_z);
        buf.write_var_int(self.dimension_id);
        // Spawn position: also uses writeBlockPosition()
        buf.write_var_int(self.spawn_position_x);
        buf.write_unsigned_var_int(self.spawn_position_y as u32);
        buf.write_var_int(self.spawn_position_z);
        Ok(())
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        Ok(Self {
            spawn_type: SpawnType::from(buf.read_var_int()?),
            // Block position: x,z signed VarInt, y unsigned VarInt
            block_position_x: buf.read_var_int()?,
            block_position_y: buf.read_unsigned_var_int()? as i32,
            block_position_z: buf.read_var_int()?,
            dimension_id: buf.read_var_int()?,
            // Spawn position: also uses readBlockPosition()
            spawn_position_x: buf.read_var_int()?,
            spawn_position_y: buf.read_unsigned_var_int()? as i32,
            spawn_position_z: buf.read_var_int()?,
        })
    }
}
