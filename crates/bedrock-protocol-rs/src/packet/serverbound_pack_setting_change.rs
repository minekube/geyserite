//! Serverbound pack setting change packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ServerboundPackSettingChangePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ServerboundPackSettingChangePacket.java
//!
//! Serializers: v844
//!
//! Packet ID: 320 (since v844)
//!
//! Tier 2 packet: Tagged union for setting value type.
//!
//! Sent from client to server when a resource pack setting changes.

use bytes::{Buf, BufMut, Bytes, BytesMut};
use uuid::Uuid;

use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Pack setting value type
#[derive(Debug, Clone, PartialEq)]
pub enum PackSettingValue {
    /// Float value (type 0)
    Float(f32),
    /// Boolean value (type 1)
    Boolean(bool),
    /// String value (type 2)
    String(String),
}

impl Default for PackSettingValue {
    fn default() -> Self {
        Self::Boolean(false)
    }
}

impl PackSettingValue {
    /// Get the type ID for serialization
    pub fn type_id(&self) -> u32 {
        match self {
            Self::Float(_) => 0,
            Self::Boolean(_) => 1,
            Self::String(_) => 2,
        }
    }
}

/// Packet ID: 320
///
/// Sent from client to server when a resource pack setting changes.
///
/// ## Version History
/// - v844: Introduced
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/ServerboundPackSettingChangePacket.java
#[derive(Debug, Clone, Default)]
pub struct ServerboundPackSettingChangePacket {
    /// Resource pack UUID
    pub pack_id: Uuid,
    /// Setting name
    pub pack_setting_name: String,
    /// Setting value
    pub pack_setting_value: PackSettingValue,
}

impl ServerboundPackSettingChangePacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 320;

    /// Create a new ServerboundPackSettingChangePacket
    pub fn new(pack_id: Uuid, name: impl Into<String>, value: PackSettingValue) -> Self {
        Self {
            pack_id,
            pack_setting_name: name.into(),
            pack_setting_value: value,
        }
    }

    /// Create with float value
    pub fn with_float(pack_id: Uuid, name: impl Into<String>, value: f32) -> Self {
        Self::new(pack_id, name, PackSettingValue::Float(value))
    }

    /// Create with boolean value
    pub fn with_bool(pack_id: Uuid, name: impl Into<String>, value: bool) -> Self {
        Self::new(pack_id, name, PackSettingValue::Boolean(value))
    }

    /// Create with string value
    pub fn with_string(pack_id: Uuid, name: impl Into<String>, value: impl Into<String>) -> Self {
        Self::new(pack_id, name, PackSettingValue::String(value.into()))
    }
}

impl BedrockPacket for ServerboundPackSettingChangePacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::Unknown // ServerboundPackSettingChange not in enum yet
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl VersionedPacket for ServerboundPackSettingChangePacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        // Write UUID as two i64 (most significant, least significant)
        let (most, least) = self.pack_id.as_u64_pair();
        buf.put_i64_le(most as i64);
        buf.put_i64_le(least as i64);

        // Write setting name
        buf.write_string(&self.pack_setting_name);

        // Write value type
        buf.write_unsigned_var_int(self.pack_setting_value.type_id());

        // Write value
        match &self.pack_setting_value {
            PackSettingValue::Float(v) => buf.put_f32_le(*v),
            PackSettingValue::Boolean(v) => buf.put_u8(if *v { 1 } else { 0 }),
            PackSettingValue::String(v) => buf.write_string(v),
        }

        Ok(())
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        // Read UUID
        if buf.remaining() < 16 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let most = buf.get_i64_le() as u64;
        let least = buf.get_i64_le() as u64;
        let pack_id = Uuid::from_u64_pair(most, least);

        // Read setting name
        let pack_setting_name = buf.read_string()?;

        // Read value type
        let value_type = buf.read_unsigned_var_int()?;

        // Read value based on type
        let pack_setting_value = match value_type {
            0 => {
                if buf.remaining() < 4 {
                    return Err(ProtocolError::BufferUnderflow);
                }
                PackSettingValue::Float(buf.get_f32_le())
            }
            1 => {
                if buf.remaining() < 1 {
                    return Err(ProtocolError::BufferUnderflow);
                }
                PackSettingValue::Boolean(buf.get_u8() != 0)
            }
            2 => PackSettingValue::String(buf.read_string()?),
            _ => return Err(ProtocolError::DeserializeError(
                format!("Invalid pack setting type: {value_type}")
            )),
        };

        Ok(Self {
            pack_id,
            pack_setting_name,
            pack_setting_value,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip_float() {
        let pack_id = Uuid::parse_str("12345678-1234-1234-1234-123456789abc").unwrap();
        let packet = ServerboundPackSettingChangePacket::with_float(
            pack_id,
            "render_distance",
            16.0,
        );

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 844).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ServerboundPackSettingChangePacket::deserialize(&mut read_buf, 844).unwrap();

        assert_eq!(decoded.pack_id, pack_id);
        assert_eq!(decoded.pack_setting_name, "render_distance");
        assert_eq!(decoded.pack_setting_value, PackSettingValue::Float(16.0));
    }

    #[test]
    fn test_roundtrip_boolean() {
        let pack_id = Uuid::new_v4();
        let packet = ServerboundPackSettingChangePacket::with_bool(
            pack_id,
            "enable_feature",
            true,
        );

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 844).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ServerboundPackSettingChangePacket::deserialize(&mut read_buf, 844).unwrap();

        assert_eq!(decoded.pack_id, pack_id);
        assert_eq!(decoded.pack_setting_name, "enable_feature");
        assert_eq!(decoded.pack_setting_value, PackSettingValue::Boolean(true));
    }

    #[test]
    fn test_roundtrip_string() {
        let pack_id = Uuid::nil();
        let packet = ServerboundPackSettingChangePacket::with_string(
            pack_id,
            "custom_setting",
            "hello world",
        );

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 844).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ServerboundPackSettingChangePacket::deserialize(&mut read_buf, 844).unwrap();

        assert_eq!(decoded.pack_id, pack_id);
        assert_eq!(decoded.pack_setting_name, "custom_setting");
        assert_eq!(decoded.pack_setting_value, PackSettingValue::String("hello world".into()));
    }

    #[test]
    fn test_pack_setting_value_type_ids() {
        assert_eq!(PackSettingValue::Float(0.0).type_id(), 0);
        assert_eq!(PackSettingValue::Boolean(false).type_id(), 1);
        assert_eq!(PackSettingValue::String(String::new()).type_id(), 2);
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(ServerboundPackSettingChangePacket::packet_id(), 320);
    }
}
