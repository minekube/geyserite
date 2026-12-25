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
    fn from_id(id: u32) -> Result<Self, ProtocolError> {
        match id {
            0 => Ok(Self::Player),
            1 => Ok(Self::Block),
            2 => Ok(Self::MinecartBlock),
            3 => Ok(Self::DevConsole),
            4 => Ok(Self::Test),
            5 => Ok(Self::AutomationPlayer),
            6 => Ok(Self::ClientAutomation),
            7 => Ok(Self::DedicatedServer),
            8 => Ok(Self::Entity),
            9 => Ok(Self::Virtual),
            10 => Ok(Self::GameArgument),
            11 => Ok(Self::EntityServer),
            12 => Ok(Self::Precompiled),
            13 => Ok(Self::GameDirectorEntityServer),
            14 => Ok(Self::Script),
            15 => Ok(Self::ExecuteContext),
            _ => Err(ProtocolError::DeserializeError(
                "Unknown legacy command origin type".to_string(),
            )),
        }
    }

    fn wire_name(self) -> &'static str {
        match self {
            Self::Player => "player",
            Self::Block => "commandblock",
            Self::MinecartBlock => "minecartcommandblock",
            Self::DevConsole => "devconsole",
            Self::Test => "test",
            Self::AutomationPlayer => "automationplayer",
            Self::ClientAutomation => "clientautomation",
            Self::DedicatedServer => "dedicatedserver",
            Self::Entity => "entity",
            Self::Virtual => "virtual",
            Self::GameArgument => "gameargument",
            Self::EntityServer => "entityserver",
            Self::Precompiled => "precompiled",
            Self::GameDirectorEntityServer => "gamedirectorentityserver",
            Self::Script => "scripting",
            Self::ExecuteContext => "executecontext",
        }
    }

    fn requires_player_id(self) -> bool {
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

    pub fn serialize(&self, buf: &mut BytesMut, version: i32) {
        if version >= 898 {
            // Cloudburst v898 writes a literal player string and a fixed-width
            // actor ID. Command origins were no longer represented on this
            // wire shape, so the enum is intentionally not emitted.
            buf.write_string(CommandOriginType::Player.wire_name());
        } else {
            buf.write_unsigned_var_int(self.origin as u32);
        }
        // Write UUID as two LE longs
        let bytes = self.uuid.as_bytes();
        let part1 = i64::from_le_bytes(bytes[0..8].try_into().unwrap());
        let part2 = i64::from_le_bytes(bytes[8..16].try_into().unwrap());
        buf.put_i64_le(part1);
        buf.put_i64_le(part2);
        buf.write_string(&self.request_id);
        if version >= 898 {
            buf.put_i64_le(self.player_id);
        } else if self.origin.requires_player_id() {
            buf.write_var_long(self.player_id);
        }
    }

    pub fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let origin = if version >= 898 {
            // Cloudburst v898 deliberately discards this string and hardcodes
            // Player. It may be opaque or forward-compatible, but must still
            // be a valid length-prefixed string for the buffer cursor.
            let _opaque_origin = buf.read_string()?;
            CommandOriginType::Player
        } else {
            CommandOriginType::from_id(buf.read_unsigned_var_int()?)?
        };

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

        let player_id = if version >= 898 {
            if buf.remaining() < 8 {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.get_i64_le()
        } else if origin.requires_player_id() {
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
        self.command_origin_data.serialize(buf, version);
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
        let command = buf.read_string_max(1000)?;
        let command_origin_data = CommandOriginData::deserialize(buf, version)?;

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
    use bytes::Buf;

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

    #[test]
    fn player_origin_uses_current_string_wire_shape_and_fixed_actor_id() {
        let uuid = Uuid::from_u128(0x00112233445566778899aabbccddeeff);
        let original = CommandRequestPacket {
            command: "/geyseritee2e marker-v1".to_string(),
            command_origin_data: CommandOriginData {
                origin: CommandOriginType::Player,
                uuid,
                request_id: "m1-request-id".to_string(),
                player_id: 0x0102_0304_0506_0708,
            },
            internal: false,
            version: 0,
        };

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 2168).unwrap();
        let mut wire = buf.clone().freeze();
        assert_eq!(wire.read_string().unwrap(), "/geyseritee2e marker-v1");
        assert_eq!(wire.read_string().unwrap(), "player");
        wire.advance(16); // UUID is two little-endian i64 values.
        assert_eq!(wire.read_string().unwrap(), "m1-request-id");
        assert_eq!(wire.get_i64_le(), 0x0102_0304_0506_0708);

        let mut decoded_wire = buf.freeze();
        let decoded = CommandRequestPacket::deserialize(&mut decoded_wire, 2168).unwrap();
        assert_eq!(decoded.command_origin_data, original.command_origin_data);
    }

    #[test]
    fn opaque_current_wire_origin_is_discarded_as_player() {
        let mut wire = BytesMut::new();
        wire.write_string("not-a-command-origin");
        wire.put_slice(&[0; 16]);
        wire.write_string("opaque-request");
        wire.put_i64_le(17);

        let origin = CommandOriginData::deserialize(&mut wire.freeze(), 2168).unwrap();
        assert_eq!(origin.origin, CommandOriginType::Player);
        assert_eq!(origin.request_id, "opaque-request");
        assert_eq!(origin.player_id, 17);
    }

    #[test]
    fn out_of_range_legacy_origin_is_rejected() {
        let mut wire = BytesMut::new();
        wire.write_unsigned_var_int(99);

        let err = CommandOriginData::deserialize(&mut wire.freeze(), 844).unwrap_err();
        assert!(matches!(
            err,
            ProtocolError::DeserializeError(message)
                if message == "Unknown legacy command origin type"
        ));
    }

    #[test]
    fn command_origin_uses_the_v898_wire_boundary() {
        let uuid = Uuid::from_u128(0x00112233445566778899aabbccddeeff);
        for origin in [CommandOriginType::DevConsole, CommandOriginType::Test] {
            let original = CommandOriginData {
                origin,
                uuid,
                request_id: "legacy-request".to_string(),
                player_id: 42,
            };

            let mut legacy = BytesMut::new();
            original.serialize(&mut legacy, 844);
            let mut legacy_wire = legacy.clone().freeze();
            assert_eq!(legacy_wire.read_unsigned_var_int().unwrap(), origin as u32);
            legacy_wire.advance(16);
            assert_eq!(legacy_wire.read_string().unwrap(), "legacy-request");
            assert_eq!(legacy_wire.read_var_long().unwrap(), 42);
            assert!(!legacy_wire.has_remaining());
            let legacy_decoded = CommandOriginData::deserialize(&mut legacy.freeze(), 844).unwrap();
            assert_eq!(legacy_decoded, original);

            let mut current = BytesMut::new();
            original.serialize(&mut current, 898);
            let mut current_wire = current.clone().freeze();
            assert_eq!(current_wire.read_string().unwrap(), "player");
            current_wire.advance(16);
            assert_eq!(current_wire.read_string().unwrap(), "legacy-request");
            assert_eq!(current_wire.get_i64_le(), 42);
            assert!(!current_wire.has_remaining());
            let current_decoded =
                CommandOriginData::deserialize(&mut current.freeze(), 898).unwrap();
            assert_eq!(current_decoded.origin, CommandOriginType::Player);
            assert_eq!(current_decoded.player_id, 42);
            assert_eq!(current_decoded.request_id, "legacy-request");
        }
    }
}
