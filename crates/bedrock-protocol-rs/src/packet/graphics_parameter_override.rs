//! GraphicsParameterOverridePacket - sent when server script changes rendering settings
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/GraphicsParameterOverridePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/GraphicsParameterOverridePacket.java
//!
//! Serializer: v859
//!
//! Packet ID: 331
//!
//! ## Version History
//! - v859: Introduced in protocol v859

use bytes::{Buf, BufMut, Bytes, BytesMut};
use std::any::Any;
use std::collections::HashMap;

use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite, Vector3f};

/// Graphics override parameter types
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/GraphicsOverrideParameterType.java
/// Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/data/GraphicsOverrideParameterType.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum GraphicsOverrideParameterType {
    #[default]
    SkyZenithColor = 0,
    SkyHorizonColor = 1,
    HorizonBlendMin = 2,
    HorizonBlendMax = 3,
    HorizonBlendStart = 4,
    HorizonBlendMieStart = 5,
    RayleighStrength = 6,
    SunMieStrength = 7,
    MoonMieStrength = 8,
    SunGlareShape = 9,
}

impl TryFrom<u8> for GraphicsOverrideParameterType {
    type Error = ProtocolError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(GraphicsOverrideParameterType::SkyZenithColor),
            1 => Ok(GraphicsOverrideParameterType::SkyHorizonColor),
            2 => Ok(GraphicsOverrideParameterType::HorizonBlendMin),
            3 => Ok(GraphicsOverrideParameterType::HorizonBlendMax),
            4 => Ok(GraphicsOverrideParameterType::HorizonBlendStart),
            5 => Ok(GraphicsOverrideParameterType::HorizonBlendMieStart),
            6 => Ok(GraphicsOverrideParameterType::RayleighStrength),
            7 => Ok(GraphicsOverrideParameterType::SunMieStrength),
            8 => Ok(GraphicsOverrideParameterType::MoonMieStrength),
            9 => Ok(GraphicsOverrideParameterType::SunGlareShape),
            _ => Err(ProtocolError::InvalidEnumValue(value as i32)),
        }
    }
}

/// Packet ID: 331
///
/// Sent from the server to the client when a server script changes the rendering settings.
///
/// ## Version History
/// - v859: Initial version
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/GraphicsParameterOverridePacket.java
#[derive(Debug, Clone, Default)]
pub struct GraphicsParameterOverridePacket {
    /// The biome identifier this override applies to
    pub biome_identifier: String,
    /// The type of graphics parameter being overridden
    pub parameter_type: GraphicsOverrideParameterType,
    /// Map of float keys to Vector3f color/parameter values
    pub values: HashMap<u32, Vector3f>,
    /// Optional scalar value, added in v924.
    pub float_value: Option<f32>,
    /// Optional vector value, added in v924.
    pub vec3_value: Option<Vector3f>,
    /// Optional player identifier, added in v1001.
    pub player_identifier: Option<String>,
    /// Whether to reset the parameter to default
    pub reset: bool,
}

impl GraphicsParameterOverridePacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 331;

    /// Create a new GraphicsParameterOverridePacket
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the biome identifier
    pub fn with_biome_identifier(mut self, biome_identifier: impl Into<String>) -> Self {
        self.biome_identifier = biome_identifier.into();
        self
    }

    /// Set the parameter type
    pub fn with_parameter_type(mut self, parameter_type: GraphicsOverrideParameterType) -> Self {
        self.parameter_type = parameter_type;
        self
    }

    /// Set whether to reset
    pub fn with_reset(mut self, reset: bool) -> Self {
        self.reset = reset;
        self
    }

    /// Add a value entry
    pub fn with_value(mut self, key: f32, value: Vector3f) -> Self {
        self.values.insert(key.to_bits(), value);
        self
    }
}

impl BedrockPacket for GraphicsParameterOverridePacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::Unknown
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl VersionedPacket for GraphicsParameterOverridePacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        // Write values map as array (VarInt length, then entries)
        // Serializer order: values (array), biomeIdentifier (string), parameterType (byte), reset (bool)
        buf.write_unsigned_var_int(self.values.len() as u32);
        for (&key_bits, value) in &self.values {
            // Key is float (stored as bits for HashMap key stability)
            buf.put_f32_le(f32::from_bits(key_bits));
            // Value is Vector3f
            value.serialize(buf);
        }

        if version >= 924 {
            match self.float_value {
                Some(value) => {
                    buf.put_u8(1);
                    buf.put_f32_le(value);
                }
                None => buf.put_u8(0),
            }
            match self.vec3_value {
                Some(value) => {
                    buf.put_u8(1);
                    value.serialize(buf);
                }
                None => buf.put_u8(0),
            }
        }

        // Write biome identifier
        buf.write_string(&self.biome_identifier);

        if version >= 1001 {
            match &self.player_identifier {
                Some(identifier) => {
                    buf.put_u8(1);
                    buf.write_string(identifier);
                }
                None => buf.put_u8(0),
            }
        }

        // Write parameter type as byte
        buf.put_u8(self.parameter_type as u8);

        // Write reset flag
        buf.put_u8(if self.reset { 1 } else { 0 });

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        // Read values map
        let values_len = buf.read_unsigned_var_int()?;
        let mut values = HashMap::with_capacity(values_len as usize);
        for _ in 0..values_len {
            if buf.remaining() < 4 {
                return Err(ProtocolError::BufferUnderflow);
            }
            let key = buf.get_f32_le();
            let value = Vector3f::deserialize(buf)?;
            values.insert(key.to_bits(), value);
        }

        let float_value = if version >= 924 && buf.read_bool()? {
            Some(buf.read_float_le()?)
        } else {
            None
        };
        let vec3_value = if version >= 924 && buf.read_bool()? {
            Some(Vector3f::deserialize(buf)?)
        } else {
            None
        };

        // Read biome identifier
        let biome_identifier = buf.read_string()?;

        let player_identifier = if version >= 1001 && buf.read_bool()? {
            Some(buf.read_string()?)
        } else {
            None
        };

        // Read parameter type
        if buf.remaining() < 1 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let parameter_type = GraphicsOverrideParameterType::try_from(buf.get_u8())?;

        // Read reset flag
        if buf.remaining() < 1 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let reset = buf.get_u8() != 0;

        Ok(Self {
            biome_identifier,
            parameter_type,
            values,
            float_value,
            vec3_value,
            player_identifier,
            reset,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip() {
        let packet = GraphicsParameterOverridePacket::new()
            .with_biome_identifier("minecraft:plains")
            .with_parameter_type(GraphicsOverrideParameterType::SkyZenithColor)
            .with_reset(false)
            .with_value(0.0, Vector3f::new(0.5, 0.6, 0.7))
            .with_value(1.0, Vector3f::new(0.8, 0.9, 1.0));

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 859).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = GraphicsParameterOverridePacket::deserialize(&mut read_buf, 859).unwrap();

        assert_eq!(decoded.biome_identifier, "minecraft:plains");
        assert_eq!(
            decoded.parameter_type,
            GraphicsOverrideParameterType::SkyZenithColor
        );
        assert_eq!(decoded.reset, false);
        assert_eq!(decoded.values.len(), 2);
    }

    #[test]
    fn test_reset_packet() {
        let packet = GraphicsParameterOverridePacket::new()
            .with_biome_identifier("minecraft:desert")
            .with_parameter_type(GraphicsOverrideParameterType::SunMieStrength)
            .with_reset(true);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 859).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = GraphicsParameterOverridePacket::deserialize(&mut read_buf, 859).unwrap();

        assert_eq!(decoded.biome_identifier, "minecraft:desert");
        assert_eq!(
            decoded.parameter_type,
            GraphicsOverrideParameterType::SunMieStrength
        );
        assert!(decoded.reset);
        assert!(decoded.values.is_empty());
    }

    #[test]
    fn test_v1001_optional_values_and_player_identifier() {
        let packet = GraphicsParameterOverridePacket {
            float_value: Some(0.5),
            vec3_value: Some(Vector3f::new(1.0, 2.0, 3.0)),
            player_identifier: Some("player".to_owned()),
            ..Default::default()
        };
        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 1001).unwrap();
        let decoded =
            GraphicsParameterOverridePacket::deserialize(&mut buf.freeze(), 1001).unwrap();
        assert_eq!(decoded.float_value, Some(0.5));
        assert_eq!(decoded.vec3_value, Some(Vector3f::new(1.0, 2.0, 3.0)));
        assert_eq!(decoded.player_identifier.as_deref(), Some("player"));
    }

    #[test]
    fn test_all_parameter_types() {
        for i in 0..=9u8 {
            let param_type = GraphicsOverrideParameterType::try_from(i).unwrap();
            assert_eq!(param_type as u8, i);
        }
        // Invalid value should error
        assert!(GraphicsOverrideParameterType::try_from(10u8).is_err());
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(GraphicsParameterOverridePacket::PACKET_ID, 331);
        assert_eq!(GraphicsParameterOverridePacket::packet_id(), 331);
    }
}
