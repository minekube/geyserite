//! Clientbound debug renderer packet
//!
//! Renders debug markers on the client (cubes, etc.).
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ClientboundDebugRendererPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ClientboundDebugRendererPacket.java
//!
//! Packet ID: 164 (since v428)

use bytes::{Buf, BufMut, Bytes, BytesMut};
use std::any::Any;

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::Vector3f;
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Debug marker type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u32)]
pub enum ClientboundDebugRendererType {
    /// Clear all debug markers
    #[default]
    ClearDebugMarkers = 0,
    /// Add a debug marker cube
    AddDebugMarkerCube = 1,
}

impl TryFrom<u32> for ClientboundDebugRendererType {
    type Error = ProtocolError;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::ClearDebugMarkers),
            1 => Ok(Self::AddDebugMarkerCube),
            _ => Err(ProtocolError::InvalidEnumValue(value as i32)),
        }
    }
}

/// Packet ID: 164
///
/// Renders debug markers on the client. Used for debugging purposes.
/// Additional fields are only present when type is AddDebugMarkerCube.
///
/// @since v428
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/ClientboundDebugRendererPacket.java
#[derive(Debug, Clone, Default)]
pub struct ClientboundDebugRendererPacket {
    /// Type of debug marker operation
    pub debug_marker_type: ClientboundDebugRendererType,

    /// Text to display with the marker (only for AddDebugMarkerCube)
    pub marker_text: String,

    /// Position of the marker (only for AddDebugMarkerCube)
    pub marker_position: Vector3f,

    /// Red color component 0.0-1.0 (only for AddDebugMarkerCube)
    pub marker_color_red: f32,

    /// Green color component 0.0-1.0 (only for AddDebugMarkerCube)
    pub marker_color_green: f32,

    /// Blue color component 0.0-1.0 (only for AddDebugMarkerCube)
    pub marker_color_blue: f32,

    /// Alpha component 0.0-1.0 (only for AddDebugMarkerCube)
    pub marker_color_alpha: f32,

    /// Duration in milliseconds (only for AddDebugMarkerCube)
    pub marker_duration: i64,
}

impl BedrockPacket for ClientboundDebugRendererPacket {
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

impl VersionedPacket for ClientboundDebugRendererPacket {
    fn packet_id() -> u32 {
        164
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        buf.write_unsigned_var_int(self.debug_marker_type as u32);

        if self.debug_marker_type == ClientboundDebugRendererType::AddDebugMarkerCube {
            buf.write_string(&self.marker_text);
            buf.write_float_le(self.marker_position.x);
            buf.write_float_le(self.marker_position.y);
            buf.write_float_le(self.marker_position.z);
            // Note: Colors are written in big-endian in original
            buf.put_f32(self.marker_color_red);
            buf.put_f32(self.marker_color_green);
            buf.put_f32(self.marker_color_blue);
            buf.put_f32(self.marker_color_alpha);
            buf.put_i64_le(self.marker_duration);
        }

        Ok(())
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        let debug_marker_type = ClientboundDebugRendererType::try_from(buf.read_unsigned_var_int()?)?;

        let (marker_text, marker_position, marker_color_red, marker_color_green, marker_color_blue, marker_color_alpha, marker_duration) =
            if debug_marker_type == ClientboundDebugRendererType::AddDebugMarkerCube {
                let text = buf.read_string()?;
                let x = buf.read_float_le()?;
                let y = buf.read_float_le()?;
                let z = buf.read_float_le()?;
                if buf.remaining() < 24 {
                    return Err(ProtocolError::BufferUnderflow);
                }
                let red = buf.get_f32();
                let green = buf.get_f32();
                let blue = buf.get_f32();
                let alpha = buf.get_f32();
                let duration = buf.get_i64_le();
                (text, Vector3f { x, y, z }, red, green, blue, alpha, duration)
            } else {
                (String::new(), Vector3f::default(), 0.0, 0.0, 0.0, 0.0, 0)
            };

        Ok(Self {
            debug_marker_type,
            marker_text,
            marker_position,
            marker_color_red,
            marker_color_green,
            marker_color_blue,
            marker_color_alpha,
            marker_duration,
        })
    }
}

impl ClientboundDebugRendererPacket {
    /// Create a clear markers packet
    pub fn clear() -> Self {
        Self {
            debug_marker_type: ClientboundDebugRendererType::ClearDebugMarkers,
            ..Default::default()
        }
    }

    /// Create an add marker cube packet
    pub fn add_cube(
        text: impl Into<String>,
        position: Vector3f,
        red: f32,
        green: f32,
        blue: f32,
        alpha: f32,
        duration_ms: i64,
    ) -> Self {
        Self {
            debug_marker_type: ClientboundDebugRendererType::AddDebugMarkerCube,
            marker_text: text.into(),
            marker_position: position,
            marker_color_red: red,
            marker_color_green: green,
            marker_color_blue: blue,
            marker_color_alpha: alpha,
            marker_duration: duration_ms,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_clear_markers_roundtrip() {
        let original = ClientboundDebugRendererPacket::clear();

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 428).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ClientboundDebugRendererPacket::deserialize(&mut read_buf, 428).unwrap();

        assert_eq!(decoded.debug_marker_type, ClientboundDebugRendererType::ClearDebugMarkers);
    }

    #[test]
    fn test_add_cube_roundtrip() {
        let original = ClientboundDebugRendererPacket::add_cube(
            "Test Marker",
            Vector3f::new(100.0, 64.0, -200.0),
            1.0,
            0.5,
            0.0,
            0.8,
            5000,
        );

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 428).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ClientboundDebugRendererPacket::deserialize(&mut read_buf, 428).unwrap();

        assert_eq!(decoded.debug_marker_type, ClientboundDebugRendererType::AddDebugMarkerCube);
        assert_eq!(decoded.marker_text, "Test Marker");
        assert_eq!(decoded.marker_position.x, 100.0);
        assert_eq!(decoded.marker_color_red, 1.0);
        assert_eq!(decoded.marker_color_green, 0.5);
        assert_eq!(decoded.marker_color_blue, 0.0);
        assert_eq!(decoded.marker_color_alpha, 0.8);
        assert_eq!(decoded.marker_duration, 5000);
    }
}
