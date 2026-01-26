//! Debug drawer packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/DebugDrawerPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/DebugDrawerPacket.java
//!
//! Packet ID: 328 (since v818)
//!
//! Sends debug geometry to the client. Meant for script debugging purposes.
//!
//! Version History:
//! - v818: Initial version
//! - v859: Adds dimension field, changes shape type encoding

use bytes::{Buf, BufMut, Bytes, BytesMut};

use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite, Vector3f};

/// Packet ID: 328
///
/// Sends debug geometry to the client for script debugging purposes.
#[derive(Debug, Clone, Default)]
pub struct DebugDrawerPacket {
    /// The list of debug shapes to render
    pub shapes: Vec<DebugShape>,
}

impl DebugDrawerPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 328;

    /// Create a new debug drawer packet
    pub fn new() -> Self {
        Self { shapes: Vec::new() }
    }

    /// Add a shape to the packet
    pub fn add_shape(&mut self, shape: DebugShape) {
        self.shapes.push(shape);
    }
}

impl BedrockPacket for DebugDrawerPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::Unknown
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl VersionedPacket for DebugDrawerPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        buf.write_unsigned_var_int(self.shapes.len() as u32);
        for shape in &self.shapes {
            if version >= 859 {
                write_shape_v859(buf, shape);
            } else {
                write_shape_v818(buf, shape);
            }
        }
        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let count = buf.read_unsigned_var_int()? as usize;
        let mut shapes = Vec::with_capacity(count);
        for _ in 0..count {
            let shape = if version >= 859 {
                read_shape_v859(buf)?
            } else {
                read_shape_v818(buf)?
            };
            shapes.push(shape);
        }
        Ok(Self { shapes })
    }
}

/// Debug shape type
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/debugshape/DebugShape.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum DebugShapeType {
    #[default]
    Line = 0,
    Box = 1,
    Sphere = 2,
    Circle = 3,
    Text = 4,
    Arrow = 5,
}

impl DebugShapeType {
    pub fn from_ordinal(ordinal: u8) -> Option<Self> {
        match ordinal {
            0 => Some(Self::Line),
            1 => Some(Self::Box),
            2 => Some(Self::Sphere),
            3 => Some(Self::Circle),
            4 => Some(Self::Text),
            5 => Some(Self::Arrow),
            _ => None,
        }
    }

    /// Convert to v859 payload type
    pub fn to_payload_type(&self) -> u32 {
        match self {
            Self::Arrow => 1,
            Self::Text => 2,
            Self::Box => 3,
            Self::Line => 4,
            Self::Sphere | Self::Circle => 5,
        }
    }
}

/// RGBA color (stored as 0xAARRGGBB)
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Color(pub u32);

impl Color {
    pub fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self(((a as u32) << 24) | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32))
    }

    pub fn from_rgb(rgb: u32) -> Self {
        Self(rgb)
    }

    pub fn r(&self) -> u8 {
        ((self.0 >> 16) & 0xFF) as u8
    }

    pub fn g(&self) -> u8 {
        ((self.0 >> 8) & 0xFF) as u8
    }

    pub fn b(&self) -> u8 {
        (self.0 & 0xFF) as u8
    }

    pub fn a(&self) -> u8 {
        ((self.0 >> 24) & 0xFF) as u8
    }
}

/// Debug shape with common properties and type-specific data
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/debugshape/DebugShape.java
/// and related types DebugBox, DebugLine, etc.
#[derive(Debug, Clone, Default)]
pub struct DebugShape {
    /// Unique shape ID
    pub id: u64,
    /// Dimension ID (since v859)
    pub dimension: i32,
    /// Shape type
    pub shape_type: Option<DebugShapeType>,
    /// Position
    pub position: Option<Vector3f>,
    /// Scale factor
    pub scale: Option<f32>,
    /// Rotation
    pub rotation: Option<Vector3f>,
    /// Time remaining before shape disappears
    pub total_time_left: Option<f32>,
    /// Color
    pub color: Option<Color>,
    /// Type-specific data
    pub data: DebugShapeData,
}

/// Type-specific debug shape data
#[derive(Debug, Clone, Default)]
pub enum DebugShapeData {
    #[default]
    None,
    /// Line shape data
    Line {
        end_position: Vector3f,
    },
    /// Box shape data
    Box {
        bounds: Vector3f,
    },
    /// Sphere shape data
    Sphere {
        segments: u8,
    },
    /// Circle shape data
    Circle {
        segments: u8,
    },
    /// Text shape data
    Text {
        text: String,
    },
    /// Arrow shape data
    Arrow {
        end_position: Option<Vector3f>,
        head_length: Option<f32>,
        head_radius: Option<f32>,
        head_segments: Option<u8>,
    },
}

// v818 serialization (original format)
fn write_shape_v818(buf: &mut BytesMut, shape: &DebugShape) {
    buf.write_unsigned_var_long(shape.id);

    // Write common data
    write_optional_u8(buf, shape.shape_type.map(|t| t as u8));
    write_optional_vec3(buf, &shape.position);
    write_optional_f32(buf, shape.scale);
    write_optional_vec3(buf, &shape.rotation);
    write_optional_f32(buf, shape.total_time_left);
    write_optional_color(buf, shape.color);

    // Write type-specific data with padding booleans
    match &shape.data {
        DebugShapeData::Arrow {
            end_position,
            head_length,
            head_radius,
            head_segments,
        } => {
            buf.put_u8(0); // padding
            buf.put_u8(0); // padding
            write_optional_vec3(buf, end_position);
            write_optional_f32(buf, *head_length);
            write_optional_f32(buf, *head_radius);
            write_optional_u8(buf, *head_segments);
        }
        DebugShapeData::Box { bounds } => {
            buf.put_u8(0); // padding
            write_optional_vec3(buf, &Some(*bounds));
            buf.put_u8(0); // padding
            buf.put_u8(0); // padding
            buf.put_u8(0); // padding
            buf.put_u8(0); // padding
        }
        DebugShapeData::Circle { segments } => {
            buf.put_u8(0); // padding
            buf.put_u8(0); // padding
            buf.put_u8(0); // padding
            buf.put_u8(0); // padding
            buf.put_u8(0); // padding
            write_optional_u8(buf, Some(*segments));
        }
        DebugShapeData::Line { end_position } => {
            buf.put_u8(0); // padding
            buf.put_u8(0); // padding
            write_optional_vec3(buf, &Some(*end_position));
            buf.put_u8(0); // padding
            buf.put_u8(0); // padding
            buf.put_u8(0); // padding
        }
        DebugShapeData::Sphere { segments } => {
            buf.put_u8(0); // padding
            buf.put_u8(0); // padding
            buf.put_u8(0); // padding
            buf.put_u8(0); // padding
            buf.put_u8(0); // padding
            write_optional_u8(buf, Some(*segments));
        }
        DebugShapeData::Text { text } => {
            write_optional_string(buf, &Some(text.clone()));
            buf.put_u8(0); // padding
            buf.put_u8(0); // padding
            buf.put_u8(0); // padding
            buf.put_u8(0); // padding
            buf.put_u8(0); // padding
        }
        DebugShapeData::None => {
            // No type, write padding for all optional fields
            buf.put_u8(0); // text
            buf.put_u8(0); // boxBounds
            buf.put_u8(0); // lineEndPosition
            buf.put_u8(0); // arrowHeadLength
            buf.put_u8(0); // arrowHeadRadius
            buf.put_u8(0); // segments
        }
    }
}

fn read_shape_v818(buf: &mut Bytes) -> Result<DebugShape, ProtocolError> {
    let id = buf.read_unsigned_var_long()?;

    // Read common data
    let shape_type = read_optional_u8(buf)?.and_then(DebugShapeType::from_ordinal);
    let position = read_optional_vec3(buf)?;
    let scale = read_optional_f32(buf)?;
    let rotation = read_optional_vec3(buf)?;
    let total_time_left = read_optional_f32(buf)?;
    let color = read_optional_color(buf)?;

    // Read type-specific fields (they're all written regardless of type in v818)
    let text = read_optional_string(buf)?;
    let box_bounds = read_optional_vec3(buf)?;
    let line_end_position = read_optional_vec3(buf)?;
    let arrow_head_length = read_optional_f32(buf)?;
    let arrow_head_radius = read_optional_f32(buf)?;
    let segments = read_optional_u8(buf)?;

    let data = match shape_type {
        Some(DebugShapeType::Arrow) => DebugShapeData::Arrow {
            end_position: line_end_position,
            head_length: arrow_head_length,
            head_radius: arrow_head_radius,
            head_segments: segments,
        },
        Some(DebugShapeType::Box) => DebugShapeData::Box {
            bounds: box_bounds.unwrap_or_default(),
        },
        Some(DebugShapeType::Circle) => DebugShapeData::Circle {
            segments: segments.unwrap_or(0),
        },
        Some(DebugShapeType::Line) => DebugShapeData::Line {
            end_position: line_end_position.unwrap_or_default(),
        },
        Some(DebugShapeType::Sphere) => DebugShapeData::Sphere {
            segments: segments.unwrap_or(0),
        },
        Some(DebugShapeType::Text) => DebugShapeData::Text {
            text: text.unwrap_or_default(),
        },
        None => DebugShapeData::None,
    };

    Ok(DebugShape {
        id,
        dimension: 0,
        shape_type,
        position,
        scale,
        rotation,
        total_time_left,
        color,
        data,
    })
}

// v859 serialization (optimized format)
fn write_shape_v859(buf: &mut BytesMut, shape: &DebugShape) {
    buf.write_unsigned_var_long(shape.id);

    // Write common data
    write_optional_u8(buf, shape.shape_type.map(|t| t as u8));
    write_optional_vec3(buf, &shape.position);
    write_optional_f32(buf, shape.scale);
    write_optional_vec3(buf, &shape.rotation);
    write_optional_f32(buf, shape.total_time_left);
    write_optional_color(buf, shape.color);

    buf.write_var_int(shape.dimension);
    buf.write_unsigned_var_int(
        shape
            .shape_type
            .map(|t| t.to_payload_type())
            .unwrap_or(0),
    );

    // Write type-specific data (no padding in v859)
    match &shape.data {
        DebugShapeData::Arrow {
            end_position,
            head_length,
            head_radius,
            head_segments,
        } => {
            write_optional_vec3(buf, end_position);
            write_optional_f32(buf, *head_length);
            write_optional_f32(buf, *head_radius);
            write_optional_u8(buf, *head_segments);
        }
        DebugShapeData::Box { bounds } => {
            bounds.serialize(buf);
        }
        DebugShapeData::Circle { segments } => {
            buf.put_u8(*segments);
        }
        DebugShapeData::Line { end_position } => {
            end_position.serialize(buf);
        }
        DebugShapeData::Sphere { segments } => {
            buf.put_u8(*segments);
        }
        DebugShapeData::Text { text } => {
            buf.write_string(text);
        }
        DebugShapeData::None => {}
    }
}

fn read_shape_v859(buf: &mut Bytes) -> Result<DebugShape, ProtocolError> {
    let id = buf.read_unsigned_var_long()?;

    // Read common data
    let shape_type = read_optional_u8(buf)?.and_then(DebugShapeType::from_ordinal);
    let position = read_optional_vec3(buf)?;
    let scale = read_optional_f32(buf)?;
    let rotation = read_optional_vec3(buf)?;
    let total_time_left = read_optional_f32(buf)?;
    let color = read_optional_color(buf)?;

    let dimension = buf.read_var_int()?;
    let _payload_type = buf.read_unsigned_var_int()?; // Unused in deserialization

    let data = match shape_type {
        Some(DebugShapeType::Arrow) => DebugShapeData::Arrow {
            end_position: read_optional_vec3(buf)?,
            head_length: read_optional_f32(buf)?,
            head_radius: read_optional_f32(buf)?,
            head_segments: read_optional_u8(buf)?,
        },
        Some(DebugShapeType::Box) => DebugShapeData::Box {
            bounds: Vector3f::deserialize(buf)?,
        },
        Some(DebugShapeType::Circle) => {
            if buf.remaining() < 1 {
                return Err(ProtocolError::BufferUnderflow);
            }
            DebugShapeData::Circle {
                segments: buf.get_u8(),
            }
        }
        Some(DebugShapeType::Line) => DebugShapeData::Line {
            end_position: Vector3f::deserialize(buf)?,
        },
        Some(DebugShapeType::Sphere) => {
            if buf.remaining() < 1 {
                return Err(ProtocolError::BufferUnderflow);
            }
            DebugShapeData::Sphere {
                segments: buf.get_u8(),
            }
        }
        Some(DebugShapeType::Text) => DebugShapeData::Text {
            text: buf.read_string()?,
        },
        None => DebugShapeData::None,
    };

    Ok(DebugShape {
        id,
        dimension,
        shape_type,
        position,
        scale,
        rotation,
        total_time_left,
        color,
        data,
    })
}

// Helper functions for optional values

fn write_optional_u8(buf: &mut BytesMut, opt: Option<u8>) {
    if let Some(val) = opt {
        buf.put_u8(1);
        buf.put_u8(val);
    } else {
        buf.put_u8(0);
    }
}

fn read_optional_u8(buf: &mut Bytes) -> Result<Option<u8>, ProtocolError> {
    if buf.remaining() < 1 {
        return Err(ProtocolError::BufferUnderflow);
    }
    if buf.get_u8() != 0 {
        if buf.remaining() < 1 {
            return Err(ProtocolError::BufferUnderflow);
        }
        Ok(Some(buf.get_u8()))
    } else {
        Ok(None)
    }
}

fn write_optional_f32(buf: &mut BytesMut, opt: Option<f32>) {
    if let Some(val) = opt {
        buf.put_u8(1);
        buf.put_f32_le(val);
    } else {
        buf.put_u8(0);
    }
}

fn read_optional_f32(buf: &mut Bytes) -> Result<Option<f32>, ProtocolError> {
    if buf.remaining() < 1 {
        return Err(ProtocolError::BufferUnderflow);
    }
    if buf.get_u8() != 0 {
        if buf.remaining() < 4 {
            return Err(ProtocolError::BufferUnderflow);
        }
        Ok(Some(buf.get_f32_le()))
    } else {
        Ok(None)
    }
}

fn write_optional_vec3(buf: &mut BytesMut, opt: &Option<Vector3f>) {
    if let Some(v) = opt {
        buf.put_u8(1);
        v.serialize(buf);
    } else {
        buf.put_u8(0);
    }
}

fn read_optional_vec3(buf: &mut Bytes) -> Result<Option<Vector3f>, ProtocolError> {
    if buf.remaining() < 1 {
        return Err(ProtocolError::BufferUnderflow);
    }
    if buf.get_u8() != 0 {
        Ok(Some(Vector3f::deserialize(buf)?))
    } else {
        Ok(None)
    }
}

fn write_optional_color(buf: &mut BytesMut, opt: Option<Color>) {
    if let Some(c) = opt {
        buf.put_u8(1);
        buf.put_i32_le(c.0 as i32);
    } else {
        buf.put_u8(0);
    }
}

fn read_optional_color(buf: &mut Bytes) -> Result<Option<Color>, ProtocolError> {
    if buf.remaining() < 1 {
        return Err(ProtocolError::BufferUnderflow);
    }
    if buf.get_u8() != 0 {
        if buf.remaining() < 4 {
            return Err(ProtocolError::BufferUnderflow);
        }
        Ok(Some(Color(buf.get_i32_le() as u32)))
    } else {
        Ok(None)
    }
}

fn write_optional_string(buf: &mut BytesMut, opt: &Option<String>) {
    if let Some(s) = opt {
        buf.put_u8(1);
        buf.write_string(s);
    } else {
        buf.put_u8(0);
    }
}

fn read_optional_string(buf: &mut Bytes) -> Result<Option<String>, ProtocolError> {
    if buf.remaining() < 1 {
        return Err(ProtocolError::BufferUnderflow);
    }
    if buf.get_u8() != 0 {
        Ok(Some(buf.read_string()?))
    } else {
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_empty_packet_roundtrip_v818() {
        let original = DebugDrawerPacket::new();

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 818).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = DebugDrawerPacket::deserialize(&mut read_buf, 818).unwrap();

        assert!(decoded.shapes.is_empty());
    }

    #[test]
    fn test_empty_packet_roundtrip_v859() {
        let original = DebugDrawerPacket::new();

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 859).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = DebugDrawerPacket::deserialize(&mut read_buf, 859).unwrap();

        assert!(decoded.shapes.is_empty());
    }

    #[test]
    fn test_line_shape_v818() {
        let shape = DebugShape {
            id: 1,
            shape_type: Some(DebugShapeType::Line),
            position: Some(Vector3f::new(0.0, 0.0, 0.0)),
            color: Some(Color::new(255, 0, 0, 255)),
            data: DebugShapeData::Line {
                end_position: Vector3f::new(10.0, 10.0, 10.0),
            },
            ..Default::default()
        };
        let mut packet = DebugDrawerPacket::new();
        packet.add_shape(shape);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 818).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = DebugDrawerPacket::deserialize(&mut read_buf, 818).unwrap();

        assert_eq!(decoded.shapes.len(), 1);
        assert_eq!(decoded.shapes[0].id, 1);
        assert_eq!(decoded.shapes[0].shape_type, Some(DebugShapeType::Line));
    }

    #[test]
    fn test_line_shape_v859() {
        let shape = DebugShape {
            id: 42,
            dimension: 1,
            shape_type: Some(DebugShapeType::Line),
            position: Some(Vector3f::new(1.0, 2.0, 3.0)),
            color: Some(Color::new(0, 255, 0, 255)),
            data: DebugShapeData::Line {
                end_position: Vector3f::new(4.0, 5.0, 6.0),
            },
            ..Default::default()
        };
        let mut packet = DebugDrawerPacket::new();
        packet.add_shape(shape);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 859).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = DebugDrawerPacket::deserialize(&mut read_buf, 859).unwrap();

        assert_eq!(decoded.shapes.len(), 1);
        assert_eq!(decoded.shapes[0].id, 42);
        assert_eq!(decoded.shapes[0].dimension, 1);
        assert_eq!(decoded.shapes[0].shape_type, Some(DebugShapeType::Line));
        if let DebugShapeData::Line { end_position } = &decoded.shapes[0].data {
            assert!((end_position.x - 4.0).abs() < f32::EPSILON);
            assert!((end_position.y - 5.0).abs() < f32::EPSILON);
            assert!((end_position.z - 6.0).abs() < f32::EPSILON);
        } else {
            panic!("Expected Line shape data");
        }
    }

    #[test]
    fn test_box_shape_v859() {
        let shape = DebugShape {
            id: 100,
            shape_type: Some(DebugShapeType::Box),
            position: Some(Vector3f::new(0.0, 64.0, 0.0)),
            color: Some(Color::new(0, 0, 255, 255)),
            data: DebugShapeData::Box {
                bounds: Vector3f::new(1.0, 1.0, 1.0),
            },
            ..Default::default()
        };
        let mut packet = DebugDrawerPacket::new();
        packet.add_shape(shape);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 859).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = DebugDrawerPacket::deserialize(&mut read_buf, 859).unwrap();

        assert_eq!(decoded.shapes.len(), 1);
        assert_eq!(decoded.shapes[0].shape_type, Some(DebugShapeType::Box));
        if let DebugShapeData::Box { bounds } = &decoded.shapes[0].data {
            assert!((bounds.x - 1.0).abs() < f32::EPSILON);
            assert!((bounds.y - 1.0).abs() < f32::EPSILON);
            assert!((bounds.z - 1.0).abs() < f32::EPSILON);
        } else {
            panic!("Expected Box shape data");
        }
    }

    #[test]
    fn test_text_shape_v859() {
        let shape = DebugShape {
            id: 200,
            shape_type: Some(DebugShapeType::Text),
            position: Some(Vector3f::new(100.0, 100.0, 100.0)),
            color: Some(Color::new(255, 255, 255, 255)),
            data: DebugShapeData::Text {
                text: "Debug Text".to_string(),
            },
            ..Default::default()
        };
        let mut packet = DebugDrawerPacket::new();
        packet.add_shape(shape);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 859).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = DebugDrawerPacket::deserialize(&mut read_buf, 859).unwrap();

        assert_eq!(decoded.shapes.len(), 1);
        assert_eq!(decoded.shapes[0].shape_type, Some(DebugShapeType::Text));
        if let DebugShapeData::Text { text } = &decoded.shapes[0].data {
            assert_eq!(text, "Debug Text");
        } else {
            panic!("Expected Text shape data");
        }
    }

    #[test]
    fn test_null_type_shape_v859() {
        // A shape with no type should be used for removal
        let shape = DebugShape {
            id: 999,
            dimension: 2,
            shape_type: None,
            ..Default::default()
        };
        let mut packet = DebugDrawerPacket::new();
        packet.add_shape(shape);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 859).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = DebugDrawerPacket::deserialize(&mut read_buf, 859).unwrap();

        assert_eq!(decoded.shapes.len(), 1);
        assert_eq!(decoded.shapes[0].id, 999);
        assert_eq!(decoded.shapes[0].dimension, 2);
        assert!(decoded.shapes[0].shape_type.is_none());
    }

    #[test]
    fn test_color_roundtrip() {
        let color = Color::new(255, 128, 64, 200);
        assert_eq!(color.r(), 255);
        assert_eq!(color.g(), 128);
        assert_eq!(color.b(), 64);
        assert_eq!(color.a(), 200);
    }

    #[test]
    fn test_multiple_shapes_v859() {
        let mut packet = DebugDrawerPacket::new();
        packet.add_shape(DebugShape {
            id: 1,
            shape_type: Some(DebugShapeType::Line),
            position: Some(Vector3f::ZERO),
            color: Some(Color::new(255, 0, 0, 255)),
            data: DebugShapeData::Line {
                end_position: Vector3f::new(1.0, 1.0, 1.0),
            },
            ..Default::default()
        });
        packet.add_shape(DebugShape {
            id: 2,
            shape_type: Some(DebugShapeType::Box),
            position: Some(Vector3f::new(5.0, 5.0, 5.0)),
            color: Some(Color::new(0, 255, 0, 255)),
            data: DebugShapeData::Box {
                bounds: Vector3f::new(2.0, 2.0, 2.0),
            },
            ..Default::default()
        });
        packet.add_shape(DebugShape {
            id: 3,
            shape_type: Some(DebugShapeType::Text),
            position: Some(Vector3f::new(10.0, 10.0, 10.0)),
            color: Some(Color::new(0, 0, 255, 255)),
            data: DebugShapeData::Text {
                text: "Test".to_string(),
            },
            ..Default::default()
        });

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 859).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = DebugDrawerPacket::deserialize(&mut read_buf, 859).unwrap();

        assert_eq!(decoded.shapes.len(), 3);
        assert_eq!(decoded.shapes[0].shape_type, Some(DebugShapeType::Line));
        assert_eq!(decoded.shapes[1].shape_type, Some(DebugShapeType::Box));
        assert_eq!(decoded.shapes[2].shape_type, Some(DebugShapeType::Text));
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(DebugDrawerPacket::PACKET_ID, 328);
        assert_eq!(DebugDrawerPacket::packet_id(), 328);
    }
}
