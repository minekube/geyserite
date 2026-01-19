//! Update soft enum packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/UpdateSoftEnumPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/UpdateSoftEnumPacket.java
//!
//! Serializer: v291/serializer/UpdateSoftEnumSerializer_v291.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/codec/v291/serializer/UpdateSoftEnumSerializer_v291.java
//!
//! Packet ID: 114 (since v291)
//!
//! Tier 2 packet: Simple structure but uses CommandEnumData serialization.
//!
//! This packet is sent by the server to update dynamic/"soft" enums that are used
//! in commands. Soft enums can have their values modified at runtime (e.g., player names,
//! scoreboard objective names).

use bytes::{Buf, BufMut, Bytes, BytesMut};
use std::collections::{HashMap, HashSet};

use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Soft enum update type
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/command/SoftEnumUpdateType.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum SoftEnumUpdateType {
    /// Add values to the enum
    #[default]
    Add = 0,
    /// Remove values from the enum
    Remove = 1,
    /// Replace all values in the enum
    Replace = 2,
}

impl SoftEnumUpdateType {
    pub fn from_id(id: u8) -> Option<Self> {
        match id {
            0 => Some(Self::Add),
            1 => Some(Self::Remove),
            2 => Some(Self::Replace),
            _ => None,
        }
    }

    pub fn id(&self) -> u8 {
        *self as u8
    }
}

/// Command enum constraint (used for constraining enum values)
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/command/CommandEnumConstraint.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(u8)]
pub enum CommandEnumConstraint {
    /// No constraint
    #[default]
    Cheats = 0,
    /// Operator permission required
    Operator = 1,
    /// Host permission required
    Host = 2,
}

impl CommandEnumConstraint {
    pub fn from_id(id: u8) -> Option<Self> {
        match id {
            0 => Some(Self::Cheats),
            1 => Some(Self::Operator),
            2 => Some(Self::Host),
            _ => None,
        }
    }

    pub fn id(&self) -> u8 {
        *self as u8
    }
}

/// Command enum data
///
/// Represents a named enumeration used in commands.
/// Soft enums have is_soft = true and can be updated at runtime.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/command/CommandEnumData.java
#[derive(Debug, Clone, Default)]
pub struct CommandEnumData {
    /// Name of the enum (e.g., "Player", "ObjectiveName")
    pub name: String,
    /// Map of enum values to their constraints
    /// For soft enums, constraints are typically empty
    pub values: HashMap<String, HashSet<CommandEnumConstraint>>,
    /// Whether this is a soft enum (can be updated at runtime)
    pub is_soft: bool,
}

impl CommandEnumData {
    /// Create a new soft enum with the given name and values
    pub fn soft_enum(name: impl Into<String>, values: Vec<String>) -> Self {
        let mut map = HashMap::new();
        for v in values {
            map.insert(v, HashSet::new());
        }
        Self {
            name: name.into(),
            values: map,
            is_soft: true,
        }
    }

    /// Create a new hard enum with the given name and values
    pub fn hard_enum(name: impl Into<String>, values: Vec<String>) -> Self {
        let mut map = HashMap::new();
        for v in values {
            map.insert(v, HashSet::new());
        }
        Self {
            name: name.into(),
            values: map,
            is_soft: false,
        }
    }

    /// Get the values as a sorted Vec (for deterministic serialization)
    pub fn values_sorted(&self) -> Vec<&String> {
        let mut values: Vec<_> = self.values.keys().collect();
        values.sort();
        values
    }

    /// Serialize the command enum (soft enum format - used for UpdateSoftEnumPacket)
    ///
    /// Soft enums are serialized as:
    /// - string name
    /// - varint count
    /// - for each value: string value
    pub fn serialize_soft(&self, buf: &mut BytesMut) {
        buf.write_string(&self.name);
        buf.write_unsigned_var_int(self.values.len() as u32);
        for value in self.values_sorted() {
            buf.write_string(value);
        }
    }

    /// Deserialize a soft enum
    pub fn deserialize_soft(buf: &mut Bytes) -> Result<Self, ProtocolError> {
        let name = buf.read_string()?;
        let count = buf.read_unsigned_var_int()? as usize;
        let mut values = HashMap::with_capacity(count);
        for _ in 0..count {
            let value = buf.read_string()?;
            values.insert(value, HashSet::new());
        }
        Ok(Self {
            name,
            values,
            is_soft: true,
        })
    }
}

/// Packet ID: 114
///
/// Sent by the server to update dynamic/"soft" enums for commands.
///
/// Soft enums are enumerations that can be modified at runtime, such as:
/// - Player names (for @p, /gamemode, etc.)
/// - Scoreboard objective names
/// - Custom command argument options
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/UpdateSoftEnumPacket.java
#[derive(Debug, Clone, Default)]
pub struct UpdateSoftEnumPacket {
    /// The soft enum to update
    pub soft_enum: CommandEnumData,
    /// Type of update to perform
    pub update_type: SoftEnumUpdateType,
}

impl UpdateSoftEnumPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 114;

    /// Create a new UpdateSoftEnumPacket
    pub fn new(soft_enum: CommandEnumData, update_type: SoftEnumUpdateType) -> Self {
        Self {
            soft_enum,
            update_type,
        }
    }

    /// Create an ADD update for the given soft enum
    pub fn add(soft_enum: CommandEnumData) -> Self {
        Self::new(soft_enum, SoftEnumUpdateType::Add)
    }

    /// Create a REMOVE update for the given soft enum
    pub fn remove(soft_enum: CommandEnumData) -> Self {
        Self::new(soft_enum, SoftEnumUpdateType::Remove)
    }

    /// Create a REPLACE update for the given soft enum
    pub fn replace(soft_enum: CommandEnumData) -> Self {
        Self::new(soft_enum, SoftEnumUpdateType::Replace)
    }
}

impl BedrockPacket for UpdateSoftEnumPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::Unknown // UPDATE_SOFT_ENUM not in enum yet
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl VersionedPacket for UpdateSoftEnumPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        // Write soft enum data
        self.soft_enum.serialize_soft(buf);
        // Write update type as byte
        buf.put_u8(self.update_type.id());
        Ok(())
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        // Read soft enum data
        let soft_enum = CommandEnumData::deserialize_soft(buf)?;
        // Read update type
        if buf.remaining() < 1 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let type_id = buf.get_u8();
        let update_type = SoftEnumUpdateType::from_id(type_id)
            .ok_or(ProtocolError::InvalidEnumValue(type_id as i32))?;

        Ok(Self {
            soft_enum,
            update_type,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_soft_enum_update_type() {
        assert_eq!(SoftEnumUpdateType::Add.id(), 0);
        assert_eq!(SoftEnumUpdateType::Remove.id(), 1);
        assert_eq!(SoftEnumUpdateType::Replace.id(), 2);
        assert_eq!(SoftEnumUpdateType::from_id(0), Some(SoftEnumUpdateType::Add));
        assert_eq!(SoftEnumUpdateType::from_id(3), None);
    }

    #[test]
    fn test_command_enum_data_soft() {
        let enum_data = CommandEnumData::soft_enum("Players", vec!["Steve".to_string(), "Alex".to_string()]);
        assert_eq!(enum_data.name, "Players");
        assert!(enum_data.is_soft);
        assert_eq!(enum_data.values.len(), 2);
        assert!(enum_data.values.contains_key("Steve"));
        assert!(enum_data.values.contains_key("Alex"));
    }

    #[test]
    fn test_roundtrip_add() {
        let soft_enum = CommandEnumData::soft_enum("TestEnum", vec!["value1".to_string(), "value2".to_string()]);
        let original = UpdateSoftEnumPacket::add(soft_enum);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = UpdateSoftEnumPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.update_type, SoftEnumUpdateType::Add);
        assert_eq!(decoded.soft_enum.name, "TestEnum");
        assert_eq!(decoded.soft_enum.values.len(), 2);
        assert!(decoded.soft_enum.is_soft);
    }

    #[test]
    fn test_roundtrip_remove() {
        let soft_enum = CommandEnumData::soft_enum("Players", vec!["OldPlayer".to_string()]);
        let original = UpdateSoftEnumPacket::remove(soft_enum);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = UpdateSoftEnumPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.update_type, SoftEnumUpdateType::Remove);
        assert_eq!(decoded.soft_enum.name, "Players");
    }

    #[test]
    fn test_roundtrip_replace() {
        let soft_enum = CommandEnumData::soft_enum(
            "Objectives",
            vec!["score".to_string(), "kills".to_string(), "deaths".to_string()],
        );
        let original = UpdateSoftEnumPacket::replace(soft_enum);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = UpdateSoftEnumPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.update_type, SoftEnumUpdateType::Replace);
        assert_eq!(decoded.soft_enum.name, "Objectives");
        assert_eq!(decoded.soft_enum.values.len(), 3);
    }

    #[test]
    fn test_empty_enum() {
        let soft_enum = CommandEnumData::soft_enum("EmptyEnum", vec![]);
        let original = UpdateSoftEnumPacket::add(soft_enum);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = UpdateSoftEnumPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.soft_enum.name, "EmptyEnum");
        assert!(decoded.soft_enum.values.is_empty());
    }
}
