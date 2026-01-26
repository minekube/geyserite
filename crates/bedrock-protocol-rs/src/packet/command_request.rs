//! Command request packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/CommandRequestPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/CommandRequestPacket.java
//!
//! Serializers:
//! - v291: org/cloudburstmc/protocol/bedrock/codec/v291/serializer/CommandRequestSerializer_v291.java
//! - v567: org/cloudburstmc/protocol/bedrock/codec/v567/serializer/CommandRequestSerializer_v567.java
//! - v898: org/cloudburstmc/protocol/bedrock/codec/v898/serializer/CommandRequestSerializer_v898.java
//!
//! Packet ID: 77
//! Added in v291
//!
//! Sent by the client to execute a command.
//! - v567: Added version field as VarInt
//! - v898: Changed version field to a string (hardcoded "latest")

use bytes::{Buf, BufMut, Bytes, BytesMut};
use uuid::Uuid;
use crate::packet::VersionedPacket;
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Command origin type - where the command originated from
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/command/CommandOriginType.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum CommandOriginType {
    #[default]
    Player = 0,
    Block = 1,
    MinecartBlock = 2,
    DevConsole = 3,
    Test = 4,
    AutomationPlayer = 5,
    ClientAutomation = 6,
    DedicatedServer = 7,
    Entity = 8,
    Virtual = 9,
    GameArgument = 10,
    EntityServer = 11,
    Precompiled = 12,
    GameDirectorEntityServer = 13,
    Script = 14,
    ExecuteContext = 15,
}

impl CommandOriginType {
    fn from_id(id: u32) -> Self {
        match id {
            0 => Self::Player,
            1 => Self::Block,
            2 => Self::MinecartBlock,
            3 => Self::DevConsole,
            4 => Self::Test,
            5 => Self::AutomationPlayer,
            6 => Self::ClientAutomation,
            7 => Self::DedicatedServer,
            8 => Self::Entity,
            9 => Self::Virtual,
            10 => Self::GameArgument,
            11 => Self::EntityServer,
            12 => Self::Precompiled,
            13 => Self::GameDirectorEntityServer,
            14 => Self::Script,
            15 => Self::ExecuteContext,
            _ => Self::Player,
        }
    }

    /// Returns true if this origin type requires player ID serialization
    fn requires_player_id(&self) -> bool {
        matches!(self, Self::DevConsole | Self::Test)
    }
}

/// Command origin data - information about where a command originated
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/command/CommandOriginData.java
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandOriginData {
    /// Type of origin
    pub origin: CommandOriginType,
    /// UUID of the command sender
    pub uuid: Uuid,
    /// Request ID string
    pub request_id: String,
    /// Player ID (only used for DevConsole and Test origins)
    pub player_id: i64,
}

impl Default for CommandOriginData {
    fn default() -> Self {
        Self {
            origin: CommandOriginType::Player,
            uuid: Uuid::nil(),
            request_id: String::new(),
            player_id: -1,
        }
    }
}

impl CommandOriginData {
    /// Create command origin for a player
    pub fn player(uuid: Uuid, request_id: impl Into<String>) -> Self {
        Self {
            origin: CommandOriginType::Player,
            uuid,
            request_id: request_id.into(),
            player_id: -1,
        }
    }

    /// Create command origin for dev console
    pub fn dev_console(uuid: Uuid, request_id: impl Into<String>, player_id: i64) -> Self {
        Self {
            origin: CommandOriginType::DevConsole,
            uuid,
            request_id: request_id.into(),
            player_id,
        }
    }

    pub fn serialize(&self, buf: &mut BytesMut) {
        buf.write_unsigned_var_int(self.origin as u32);
        // Write UUID as two LE longs
        let bytes = self.uuid.as_bytes();
        let part1 = i64::from_le_bytes(bytes[0..8].try_into().unwrap());
        let part2 = i64::from_le_bytes(bytes[8..16].try_into().unwrap());
        buf.put_i64_le(part1);
        buf.put_i64_le(part2);
        buf.write_string(&self.request_id);
        if self.origin.requires_player_id() {
            buf.write_var_long(self.player_id);
        }
    }

    pub fn deserialize(buf: &mut Bytes) -> Result<Self, ProtocolError> {
        let origin = CommandOriginType::from_id(buf.read_unsigned_var_int()?);

        // Read UUID as two LE longs
        if buf.remaining() < 16 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let part1 = buf.get_i64_le();
        let part2 = buf.get_i64_le();
        let mut uuid_bytes = [0u8; 16];
        uuid_bytes[0..8].copy_from_slice(&part1.to_le_bytes());
        uuid_bytes[8..16].copy_from_slice(&part2.to_le_bytes());
        let uuid = Uuid::from_bytes(uuid_bytes);

        let request_id = buf.read_string()?;

        let player_id = if origin.requires_player_id() {
            buf.read_var_long()?
        } else {
            -1
        };

        Ok(Self {
            origin,
            uuid,
            request_id,
            player_id,
        })
    }
}

/// Packet ID: 77
///
/// Sent by the client to execute a command.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/CommandRequestPacket.java
#[derive(Debug, Clone, Default)]
pub struct CommandRequestPacket {
    /// The command string (e.g., "/gamemode creative")
    pub command: String,
    /// Origin information about where the command came from
    pub command_origin_data: CommandOriginData,
    /// Whether this is an internal command
    pub internal: bool,
    /// Version number (added in v567)
    pub version: i32,
}

impl CommandRequestPacket {
    pub fn new() -> Self {
        Self::default()
    }

    /// Create a player command request
    pub fn player_command(command: impl Into<String>, uuid: Uuid) -> Self {
        Self {
            command: command.into(),
            command_origin_data: CommandOriginData::player(uuid, ""),
            internal: false,
            version: 0,
        }
    }
}

impl VersionedPacket for CommandRequestPacket {
    fn packet_id() -> u32 {
        77
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        buf.write_string(&self.command);
        self.command_origin_data.serialize(buf);
        buf.put_u8(if self.internal { 1 } else { 0 });

        // Version field added in v567, changed to string in v898
        if version >= 898 {
            // v898+: Write "latest" string (hardcoded per Java impl)
            buf.write_string("latest");
        } else if version >= 567 {
            // v567-v897: Write version as VarInt
            buf.write_var_int(self.version);
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let command = buf.read_string()?;
        let command_origin_data = CommandOriginData::deserialize(buf)?;

        if buf.remaining() < 1 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let internal = buf.get_u8() != 0;

        // Version field added in v567, changed to string in v898
        let cmd_version = if version >= 898 {
            // v898+: Read and discard string, hardcode version to 48 (per Java impl)
            let _version_string = buf.read_string()?;
            48
        } else if version >= 567 {
            // v567-v897: Read version as VarInt
            buf.read_var_int()?
        } else {
            0
        };

        Ok(Self {
            command,
            command_origin_data,
            internal,
            version: cmd_version,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_command_request_v291() {
        let uuid = Uuid::new_v4();
        let original = CommandRequestPacket {
            command: "/gamemode creative".to_string(),
            command_origin_data: CommandOriginData::player(uuid, "req-123"),
            internal: false,
            version: 0,
        };

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = CommandRequestPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.command, "/gamemode creative");
        assert_eq!(decoded.command_origin_data.origin, CommandOriginType::Player);
        assert_eq!(decoded.command_origin_data.uuid, uuid);
        assert_eq!(decoded.command_origin_data.request_id, "req-123");
        assert!(!decoded.internal);
    }

    #[test]
    fn test_command_request_v567() {
        let uuid = Uuid::new_v4();
        let original = CommandRequestPacket {
            command: "/say hello".to_string(),
            command_origin_data: CommandOriginData::player(uuid, ""),
            internal: true,
            version: 42,
        };

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 567).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = CommandRequestPacket::deserialize(&mut read_buf, 567).unwrap();

        assert_eq!(decoded.command, "/say hello");
        assert!(decoded.internal);
        assert_eq!(decoded.version, 42);
    }

    #[test]
    fn test_dev_console_origin() {
        let uuid = Uuid::new_v4();
        let original = CommandRequestPacket {
            command: "/op player".to_string(),
            command_origin_data: CommandOriginData::dev_console(uuid, "console", 12345),
            internal: false,
            version: 0,
        };

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = CommandRequestPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.command_origin_data.origin, CommandOriginType::DevConsole);
        assert_eq!(decoded.command_origin_data.player_id, 12345);
    }

    #[test]
    fn test_command_request_v898() {
        let uuid = Uuid::new_v4();
        let original = CommandRequestPacket {
            command: "/tp @s 0 64 0".to_string(),
            command_origin_data: CommandOriginData::player(uuid, "request-456"),
            internal: false,
            version: 99, // This value should be ignored in v898+
        };

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 898).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = CommandRequestPacket::deserialize(&mut read_buf, 898).unwrap();

        assert_eq!(decoded.command, "/tp @s 0 64 0");
        assert_eq!(decoded.command_origin_data.origin, CommandOriginType::Player);
        assert_eq!(decoded.command_origin_data.uuid, uuid);
        assert_eq!(decoded.command_origin_data.request_id, "request-456");
        assert!(!decoded.internal);
        // v898 hardcodes version to 48 regardless of input
        assert_eq!(decoded.version, 48);
    }
}
