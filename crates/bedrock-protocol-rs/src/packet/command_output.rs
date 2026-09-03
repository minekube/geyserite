//! Command output packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/CommandOutputPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/CommandOutputPacket.java
//!
//! Serializers:
//! - v291: org/cloudburstmc/protocol/bedrock/codec/v291/serializer/CommandOutputSerializer_v291.java
//! - v898: org/cloudburstmc/protocol/bedrock/codec/v898/serializer/CommandOutputSerializer_v898.java
//!
//! Packet ID: 79
//!
//! Sent by the server to respond to a command execution.
//!
//! v898 changes:
//! - Type field: Changed from byte ordinal to string ("none", "lastoutput", etc.)
//! - Success count: Changed from VarInt to little-endian i32
//! - Data field: Changed from conditional (only if type == DATA_SET) to optional null pattern
//! - Message field order: Changed from (internal, messageId, parameters) to (messageId, internal, parameters)

use bytes::{Buf, BufMut, Bytes, BytesMut};

use crate::packet::command_request::CommandOriginData;
use crate::packet::VersionedPacket;
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Output types for command results
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/command/CommandOutputType.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum CommandOutputType {
    #[default]
    None = 0,
    LastOutput = 1,
    Silent = 2,
    AllOutput = 3,
    DataSet = 4,
}

impl CommandOutputType {
    fn from_ordinal(ordinal: u8) -> Self {
        match ordinal {
            0 => Self::None,
            1 => Self::LastOutput,
            2 => Self::Silent,
            3 => Self::AllOutput,
            4 => Self::DataSet,
            _ => Self::None,
        }
    }

    /// Returns the string representation used in v898+
    fn to_string_v898(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::LastOutput => "lastoutput",
            Self::Silent => "silent",
            Self::AllOutput => "alloutput",
            Self::DataSet => "dataset",
        }
    }

    /// Parses from string used in v898+
    fn from_string_v898(s: &str) -> Self {
        match s {
            "none" => Self::None,
            "lastoutput" => Self::LastOutput,
            "silent" => Self::Silent,
            "alloutput" => Self::AllOutput,
            "dataset" => Self::DataSet,
            _ => Self::None,
        }
    }
}

/// A message in command output
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/command/CommandOutputMessage.java
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CommandOutputMessage {
    /// Whether this is an internal message
    pub internal: bool,
    /// The message identifier
    pub message_id: String,
    /// Parameters for the message
    pub parameters: Vec<String>,
}

impl CommandOutputMessage {
    /// Create a new command output message
    pub fn new(internal: bool, message_id: impl Into<String>, parameters: Vec<String>) -> Self {
        Self {
            internal,
            message_id: message_id.into(),
            parameters,
        }
    }

    fn serialize_v291(&self, buf: &mut BytesMut) {
        buf.put_u8(if self.internal { 1 } else { 0 });
        buf.write_string(&self.message_id);
        buf.write_unsigned_var_int(self.parameters.len() as u32);
        for param in &self.parameters {
            buf.write_string(param);
        }
    }

    fn deserialize_v291(buf: &mut Bytes) -> Result<Self, ProtocolError> {
        if buf.remaining() < 1 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let internal = buf.get_u8() != 0;
        let message_id = buf.read_string()?;
        let param_count = buf.read_unsigned_var_int()?;
        let mut parameters = Vec::with_capacity(param_count as usize);
        for _ in 0..param_count {
            parameters.push(buf.read_string()?);
        }
        Ok(Self {
            internal,
            message_id,
            parameters,
        })
    }

    fn serialize_v898(&self, buf: &mut BytesMut) {
        buf.write_string(&self.message_id);
        buf.put_u8(if self.internal { 1 } else { 0 });
        buf.write_unsigned_var_int(self.parameters.len() as u32);
        for param in &self.parameters {
            buf.write_string(param);
        }
    }

    fn deserialize_v898(buf: &mut Bytes) -> Result<Self, ProtocolError> {
        let message_id = buf.read_string()?;
        if buf.remaining() < 1 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let internal = buf.get_u8() != 0;
        let param_count = buf.read_unsigned_var_int()?;
        let mut parameters = Vec::with_capacity(param_count as usize);
        for _ in 0..param_count {
            parameters.push(buf.read_string()?);
        }
        Ok(Self {
            internal,
            message_id,
            parameters,
        })
    }
}

/// Command output packet
///
/// Sent by the server to respond to a command execution.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/CommandOutputPacket.java
#[derive(Debug, Clone, Default)]
pub struct CommandOutputPacket {
    /// Origin data about the command that was executed
    pub command_origin_data: CommandOriginData,
    /// Type of output
    pub output_type: CommandOutputType,
    /// Number of successful commands executed
    pub success_count: i32,
    /// Output messages
    pub messages: Vec<CommandOutputMessage>,
    /// Additional data (only used when type is DataSet)
    pub data: Option<String>,
}

impl CommandOutputPacket {
    pub fn new() -> Self {
        Self::default()
    }
}

impl VersionedPacket for CommandOutputPacket {
    fn packet_id() -> u32 {
        79
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        self.command_origin_data.serialize(buf, version);

        if version >= 898 {
            // v898+: Type as string, success count as i32 LE
            buf.write_string(self.output_type.to_string_v898());
            buf.put_i32_le(self.success_count);

            // Messages array
            buf.write_unsigned_var_int(self.messages.len() as u32);
            for msg in &self.messages {
                msg.serialize_v898(buf);
            }

            // Data as optional null (write boolean + string if present)
            if let Some(ref data) = self.data {
                buf.put_u8(1); // has value
                buf.write_string(data);
            } else {
                buf.put_u8(0); // null
            }
        } else {
            // v291-v897: Type as byte, success count as VarInt
            buf.put_u8(self.output_type as u8);
            buf.write_unsigned_var_int(self.success_count as u32);

            // Messages array
            buf.write_unsigned_var_int(self.messages.len() as u32);
            for msg in &self.messages {
                msg.serialize_v291(buf);
            }

            // Data only if type is DataSet
            if self.output_type == CommandOutputType::DataSet {
                buf.write_string(self.data.as_deref().unwrap_or(""));
            }
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let command_origin_data = CommandOriginData::deserialize(buf, version)?;

        if version >= 898 {
            // v898+: Type as string, success count as i32 LE
            let type_str = buf.read_string()?;
            let output_type = CommandOutputType::from_string_v898(&type_str);

            if buf.remaining() < 4 {
                return Err(ProtocolError::BufferUnderflow);
            }
            let success_count = buf.get_i32_le();

            // Messages array
            let msg_count = buf.read_unsigned_var_int()?;
            let mut messages = Vec::with_capacity(msg_count as usize);
            for _ in 0..msg_count {
                messages.push(CommandOutputMessage::deserialize_v898(buf)?);
            }

            // Data as optional null
            if buf.remaining() < 1 {
                return Err(ProtocolError::BufferUnderflow);
            }
            let has_data = buf.get_u8() != 0;
            let data = if has_data {
                Some(buf.read_string()?)
            } else {
                None
            };

            Ok(Self {
                command_origin_data,
                output_type,
                success_count,
                messages,
                data,
            })
        } else {
            // v291-v897: Type as byte, success count as VarInt
            if buf.remaining() < 1 {
                return Err(ProtocolError::BufferUnderflow);
            }
            let output_type = CommandOutputType::from_ordinal(buf.get_u8());
            let success_count = buf.read_unsigned_var_int()? as i32;

            // Messages array
            let msg_count = buf.read_unsigned_var_int()?;
            let mut messages = Vec::with_capacity(msg_count as usize);
            for _ in 0..msg_count {
                messages.push(CommandOutputMessage::deserialize_v291(buf)?);
            }

            // Data only if type is DataSet
            let data = if output_type == CommandOutputType::DataSet {
                Some(buf.read_string()?)
            } else {
                None
            };

            Ok(Self {
                command_origin_data,
                output_type,
                success_count,
                messages,
                data,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packet::command_request::CommandOriginType;
    use uuid::Uuid;

    #[test]
    fn test_command_output_v291() {
        let uuid = Uuid::new_v4();
        let original = CommandOutputPacket {
            command_origin_data: crate::packet::command_request::CommandOriginData::player(
                uuid,
                "test-request",
            ),
            output_type: CommandOutputType::AllOutput,
            success_count: 1,
            messages: vec![CommandOutputMessage::new(
                false,
                "commands.message.success",
                vec!["player".to_string()],
            )],
            data: None,
        };

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = CommandOutputPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.output_type, CommandOutputType::AllOutput);
        assert_eq!(decoded.success_count, 1);
        assert_eq!(decoded.messages.len(), 1);
        assert_eq!(decoded.messages[0].message_id, "commands.message.success");
        assert!(!decoded.messages[0].internal);
        assert_eq!(decoded.messages[0].parameters, vec!["player"]);
        assert!(decoded.data.is_none());
    }

    #[test]
    fn test_command_output_v291_with_data() {
        let uuid = Uuid::new_v4();
        let original = CommandOutputPacket {
            command_origin_data: crate::packet::command_request::CommandOriginData::player(
                uuid, "",
            ),
            output_type: CommandOutputType::DataSet,
            success_count: 5,
            messages: vec![],
            data: Some("some json data".to_string()),
        };

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = CommandOutputPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.output_type, CommandOutputType::DataSet);
        assert_eq!(decoded.success_count, 5);
        assert_eq!(decoded.data, Some("some json data".to_string()));
    }

    #[test]
    fn test_command_output_v898() {
        let uuid = Uuid::new_v4();
        let original = CommandOutputPacket {
            command_origin_data: crate::packet::command_request::CommandOriginData::player(
                uuid,
                "test-request-898",
            ),
            output_type: CommandOutputType::LastOutput,
            success_count: 3,
            messages: vec![
                CommandOutputMessage::new(true, "internal.message", vec![]),
                CommandOutputMessage::new(
                    false,
                    "public.message",
                    vec!["arg1".to_string(), "arg2".to_string()],
                ),
            ],
            data: None,
        };

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 898).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = CommandOutputPacket::deserialize(&mut read_buf, 898).unwrap();

        assert_eq!(decoded.output_type, CommandOutputType::LastOutput);
        assert_eq!(decoded.success_count, 3);
        assert_eq!(decoded.messages.len(), 2);
        assert!(decoded.messages[0].internal);
        assert_eq!(decoded.messages[0].message_id, "internal.message");
        assert!(!decoded.messages[1].internal);
        assert_eq!(decoded.messages[1].message_id, "public.message");
        assert_eq!(decoded.messages[1].parameters, vec!["arg1", "arg2"]);
        assert!(decoded.data.is_none());
    }

    #[test]
    fn test_command_output_v898_with_data() {
        let uuid = Uuid::new_v4();
        let original = CommandOutputPacket {
            command_origin_data: crate::packet::command_request::CommandOriginData::player(
                uuid, "",
            ),
            output_type: CommandOutputType::DataSet,
            success_count: 10,
            messages: vec![],
            data: Some("{\"result\": \"success\"}".to_string()),
        };

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 898).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = CommandOutputPacket::deserialize(&mut read_buf, 898).unwrap();

        assert_eq!(decoded.output_type, CommandOutputType::DataSet);
        assert_eq!(decoded.success_count, 10);
        assert_eq!(decoded.data, Some("{\"result\": \"success\"}".to_string()));
    }

    #[test]
    fn command_output_origin_uses_the_v898_boundary() {
        let uuid = Uuid::from_u128(0x00112233445566778899aabbccddeeff);
        for origin in [CommandOriginType::DevConsole, CommandOriginType::Test] {
            let original = CommandOutputPacket {
                command_origin_data: CommandOriginData {
                    origin,
                    uuid,
                    request_id: "output-request".to_string(),
                    player_id: 73,
                },
                output_type: CommandOutputType::None,
                success_count: 0,
                messages: vec![],
                data: None,
            };

            let mut legacy = BytesMut::new();
            original.serialize(&mut legacy, 844).unwrap();
            let mut legacy_wire = legacy.clone().freeze();
            assert_eq!(legacy_wire.read_unsigned_var_int().unwrap(), origin as u32);
            legacy_wire.advance(16);
            assert_eq!(legacy_wire.read_string().unwrap(), "output-request");
            assert_eq!(legacy_wire.read_var_long().unwrap(), 73);
            let legacy_decoded = CommandOutputPacket::deserialize(&mut legacy.freeze(), 844).unwrap();
            assert_eq!(legacy_decoded.command_origin_data, original.command_origin_data);

            let mut current = BytesMut::new();
            original.serialize(&mut current, 2168).unwrap();
            let current_decoded =
                CommandOutputPacket::deserialize(&mut current.freeze(), 2168).unwrap();
            assert_eq!(current_decoded.command_origin_data.origin, CommandOriginType::Player);
            assert_eq!(current_decoded.command_origin_data.player_id, 73);
            assert_eq!(current_decoded.command_origin_data.request_id, "output-request");
        }
    }

    #[test]
    fn test_command_output_type_strings() {
        assert_eq!(CommandOutputType::None.to_string_v898(), "none");
        assert_eq!(CommandOutputType::LastOutput.to_string_v898(), "lastoutput");
        assert_eq!(CommandOutputType::Silent.to_string_v898(), "silent");
        assert_eq!(CommandOutputType::AllOutput.to_string_v898(), "alloutput");
        assert_eq!(CommandOutputType::DataSet.to_string_v898(), "dataset");

        assert_eq!(
            CommandOutputType::from_string_v898("none"),
            CommandOutputType::None
        );
        assert_eq!(
            CommandOutputType::from_string_v898("lastoutput"),
            CommandOutputType::LastOutput
        );
        assert_eq!(
            CommandOutputType::from_string_v898("silent"),
            CommandOutputType::Silent
        );
        assert_eq!(
            CommandOutputType::from_string_v898("alloutput"),
            CommandOutputType::AllOutput
        );
        assert_eq!(
            CommandOutputType::from_string_v898("dataset"),
            CommandOutputType::DataSet
        );
        assert_eq!(
            CommandOutputType::from_string_v898("unknown"),
            CommandOutputType::None
        );
    }
}
