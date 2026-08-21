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
//! - v924: Makes dimension optional on the wire and adds entity attachment
//! - v975: Adds maximum render distance and extended text rendering options
//! - v1001: Adds cylinder, pyramid, ellipsoid, and cone shapes

use bytes::{Buf, BufMut, Bytes, BytesMut};

use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite, Vector2f, Vector3f};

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
        BedrockPacketType::DebugDrawer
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
            if shape.shape_type != shape.data.shape_type() {
                return Err(ProtocolError::SerializeError(
                    "debug shape type does not match its payload".to_owned(),
                ));
            }
            if version >= 1001 {
                write_shape_v1001(buf, shape)?;
            } else if version >= 975 {
                write_shape_v975(buf, shape)?;
            } else if version >= 924 {
                write_shape_v924(buf, shape)?;
            } else if version >= 859 {
                write_shape_v859(buf, shape)?;
            } else {
                write_shape_v818(buf, shape)?;
            }
        }
        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let count = buf.read_unsigned_var_int()? as usize;
        let mut shapes = Vec::with_capacity(count);
        for _ in 0..count {
            let shape = if version >= 1001 {
                read_shape_v1001(buf)?
            } else if version >= 975 {
                read_shape_v975(buf)?
            } else if version >= 924 {
                read_shape_v924(buf)?
            } else if version >= 859 {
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
    Cylinder = 6,
    Pyramid = 7,
    Ellipsoid = 8,
    Cone = 9,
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
            6 => Some(Self::Cylinder),
            7 => Some(Self::Pyramid),
            8 => Some(Self::Ellipsoid),
            9 => Some(Self::Cone),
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
            Self::Cylinder => 6,
            Self::Pyramid => 7,
            Self::Ellipsoid => 8,
            Self::Cone => 9,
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
    /// Runtime entity to which this shape is attached (since v924)
    pub attached_to_entity_id: Option<u64>,
    /// Maximum distance at which this shape is rendered (since v975)
    pub maximum_render_distance: Option<f32>,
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
        use_rotation: bool,
        background_color: Option<Color>,
        depth_test: bool,
        show_backface: bool,
        show_text_backface: bool,
    },
    /// Arrow shape data
    Arrow {
        end_position: Option<Vector3f>,
        head_length: Option<f32>,
        head_radius: Option<f32>,
        head_segments: Option<u8>,
    },
    /// Cylinder shape data (since v1001)
    Cylinder {
        radius_x: Vector2f,
        radius_z: Vector2f,
        height: f32,
        segments: u8,
    },
    /// Pyramid shape data (since v1001)
    Pyramid {
        width: f32,
        depth: Option<f32>,
        height: f32,
    },
    /// Ellipsoid shape data (since v1001)
    Ellipsoid { radii: Vector3f, segments: u8 },
    /// Cone shape data (since v1001)
    Cone {
        radii: Vector2f,
        height: f32,
        segments: u8,
    },
}

impl DebugShapeData {
    fn shape_type(&self) -> Option<DebugShapeType> {
        match self {
            Self::None => None,
            Self::Line { .. } => Some(DebugShapeType::Line),
            Self::Box { .. } => Some(DebugShapeType::Box),
            Self::Sphere { .. } => Some(DebugShapeType::Sphere),
            Self::Circle { .. } => Some(DebugShapeType::Circle),
            Self::Text { .. } => Some(DebugShapeType::Text),
            Self::Arrow { .. } => Some(DebugShapeType::Arrow),
            Self::Cylinder { .. } => Some(DebugShapeType::Cylinder),
            Self::Pyramid { .. } => Some(DebugShapeType::Pyramid),
            Self::Ellipsoid { .. } => Some(DebugShapeType::Ellipsoid),
            Self::Cone { .. } => Some(DebugShapeType::Cone),
        }
    }
}

// v818 serialization (original format)
fn write_shape_v818(buf: &mut BytesMut, shape: &DebugShape) -> Result<(), ProtocolError> {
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
        DebugShapeData::Text { text, .. } => {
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
        DebugShapeData::Cylinder { .. }
        | DebugShapeData::Pyramid { .. }
        | DebugShapeData::Ellipsoid { .. }
        | DebugShapeData::Cone { .. } => {
            return Err(ProtocolError::SerializeError(
                "v1001 debug shape used with an older codec".to_owned(),
            ));
        }
    }
    Ok(())
}

fn read_shape_v818(buf: &mut Bytes) -> Result<DebugShape, ProtocolError> {
    let id = buf.read_unsigned_var_long()?;

    // Read common data
    let shape_type = read_optional_shape_type(buf)?;
    let position = read_optional_vec3(buf)?;
    let scale = read_optional_f32(buf)?;
    let rotation = read_optional_vec3(buf)?;
    let total_time_left = read_optional_f32(buf)?;
    let color = read_optional_opaque_color(buf)?;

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
            use_rotation: false,
            background_color: None,
            depth_test: false,
            show_backface: false,
            show_text_backface: false,
        },
        Some(DebugShapeType::Cylinder)
        | Some(DebugShapeType::Pyramid)
        | Some(DebugShapeType::Ellipsoid)
        | Some(DebugShapeType::Cone) => {
            return Err(ProtocolError::InvalidEnumValue(shape_type.unwrap() as i32));
        }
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
        attached_to_entity_id: None,
        maximum_render_distance: None,
        data,
    })
}

// v859 serialization (optimized format)
fn write_shape_v859(buf: &mut BytesMut, shape: &DebugShape) -> Result<(), ProtocolError> {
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

    write_payload_v859(buf, &shape.data)
}

fn write_payload_v859(
    buf: &mut BytesMut,
    data: &DebugShapeData,
) -> Result<(), ProtocolError> {
    // Type-specific data has no padding from v859 onward.
    match data {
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
        DebugShapeData::Text { text, .. } => {
            buf.write_string(text);
        }
        DebugShapeData::None => {}
        DebugShapeData::Cylinder { .. }
        | DebugShapeData::Pyramid { .. }
        | DebugShapeData::Ellipsoid { .. }
        | DebugShapeData::Cone { .. } => {
            return Err(ProtocolError::SerializeError(
                "v1001 debug shape used with an older codec".to_owned(),
            ));
        }
    }
    Ok(())
}

fn read_shape_v859(buf: &mut Bytes) -> Result<DebugShape, ProtocolError> {
    let id = buf.read_unsigned_var_long()?;

    // Read common data
    let shape_type = read_optional_shape_type(buf)?;
    let position = read_optional_vec3(buf)?;
    let scale = read_optional_f32(buf)?;
    let rotation = read_optional_vec3(buf)?;
    let total_time_left = read_optional_f32(buf)?;
    let color = read_optional_opaque_color(buf)?;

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
            use_rotation: false,
            background_color: None,
            depth_test: false,
            show_backface: false,
            show_text_backface: false,
        },
        Some(DebugShapeType::Cylinder)
        | Some(DebugShapeType::Pyramid)
        | Some(DebugShapeType::Ellipsoid)
        | Some(DebugShapeType::Cone) => {
            return Err(ProtocolError::InvalidEnumValue(shape_type.unwrap() as i32));
        }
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
        attached_to_entity_id: None,
        maximum_render_distance: None,
        data,
    })
}

fn write_common_v924(buf: &mut BytesMut, shape: &DebugShape) {
    buf.write_unsigned_var_long(shape.id);
    write_optional_u8(buf, shape.shape_type.map(|shape_type| shape_type as u8));
    write_optional_vec3(buf, &shape.position);
    write_optional_f32(buf, shape.scale);
    write_optional_vec3(buf, &shape.rotation);
    write_optional_f32(buf, shape.total_time_left);
    write_optional_color(buf, shape.color);

    // Java's primitive `int` is boxed to a non-null Integer here.
    buf.put_u8(1);
    buf.write_var_int(shape.dimension);
    write_optional_u64(buf, shape.attached_to_entity_id);
}

fn write_common_v975(buf: &mut BytesMut, shape: &DebugShape) {
    buf.write_unsigned_var_long(shape.id);
    write_optional_u8(buf, shape.shape_type.map(|shape_type| shape_type as u8));
    write_optional_vec3(buf, &shape.position);
    write_optional_f32(buf, shape.scale);
    write_optional_vec3(buf, &shape.rotation);
    write_optional_f32(buf, shape.total_time_left);
    write_optional_f32(buf, shape.maximum_render_distance);
    write_optional_color(buf, shape.color);

    buf.put_u8(1);
    buf.write_var_int(shape.dimension);
    write_optional_u64(buf, shape.attached_to_entity_id);
}

fn write_shape_v924(buf: &mut BytesMut, shape: &DebugShape) -> Result<(), ProtocolError> {
    write_common_v924(buf, shape);
    buf.write_unsigned_var_int(
        shape
            .shape_type
            .map(|shape_type| shape_type.to_payload_type())
            .unwrap_or(0),
    );
    write_payload_v859(buf, &shape.data)
}

fn write_shape_v975(buf: &mut BytesMut, shape: &DebugShape) -> Result<(), ProtocolError> {
    write_common_v975(buf, shape);
    buf.write_unsigned_var_int(
        shape
            .shape_type
            .map(|shape_type| shape_type.to_payload_type())
            .unwrap_or(0),
    );

    if let DebugShapeData::Text {
        text,
        use_rotation,
        background_color,
        depth_test,
        show_backface,
        show_text_backface,
    } = &shape.data
    {
        buf.write_string(text);
        buf.put_u8(u8::from(*use_rotation));
        write_optional_color(buf, *background_color);
        buf.put_u8(u8::from(*depth_test));
        buf.put_u8(u8::from(*show_backface));
        buf.put_u8(u8::from(*show_text_backface));
        Ok(())
    } else {
        write_payload_v859(buf, &shape.data)
    }
}

fn write_shape_v1001(buf: &mut BytesMut, shape: &DebugShape) -> Result<(), ProtocolError> {
    match &shape.data {
        DebugShapeData::Cylinder {
            radius_x,
            radius_z,
            height,
            segments,
        } => {
            write_common_v975(buf, shape);
            buf.write_unsigned_var_int(DebugShapeType::Cylinder.to_payload_type());
            radius_x.serialize(buf);
            radius_z.serialize(buf);
            buf.put_f32_le(*height);
            buf.put_u8(*segments);
            Ok(())
        }
        DebugShapeData::Pyramid {
            width,
            depth,
            height,
        } => {
            write_common_v975(buf, shape);
            buf.write_unsigned_var_int(DebugShapeType::Pyramid.to_payload_type());
            buf.put_f32_le(*width);
            write_optional_f32(buf, *depth);
            buf.put_f32_le(*height);
            Ok(())
        }
        DebugShapeData::Ellipsoid { radii, segments } => {
            write_common_v975(buf, shape);
            buf.write_unsigned_var_int(DebugShapeType::Ellipsoid.to_payload_type());
            radii.serialize(buf);
            buf.put_u8(*segments);
            Ok(())
        }
        DebugShapeData::Cone {
            radii,
            height,
            segments,
        } => {
            write_common_v975(buf, shape);
            buf.write_unsigned_var_int(DebugShapeType::Cone.to_payload_type());
            radii.serialize(buf);
            buf.put_f32_le(*height);
            buf.put_u8(*segments);
            Ok(())
        }
        _ => write_shape_v975(buf, shape),
    }
}

struct CommonShapeData {
    id: u64,
    shape_type: Option<DebugShapeType>,
    position: Option<Vector3f>,
    scale: Option<f32>,
    rotation: Option<Vector3f>,
    total_time_left: Option<f32>,
    maximum_render_distance: Option<f32>,
    color: Option<Color>,
    dimension: i32,
    attached_to_entity_id: Option<u64>,
}

fn read_common_v924(
    buf: &mut Bytes,
    has_maximum_render_distance: bool,
) -> Result<CommonShapeData, ProtocolError> {
    let id = buf.read_unsigned_var_long()?;
    let shape_type = read_optional_shape_type(buf)?;
    let position = read_optional_vec3(buf)?;
    let scale = read_optional_f32(buf)?;
    let rotation = read_optional_vec3(buf)?;
    let total_time_left = read_optional_f32(buf)?;
    let maximum_render_distance = if has_maximum_render_distance {
        read_optional_f32(buf)?
    } else {
        None
    };
    let color = read_optional_opaque_color(buf)?;
    let dimension = if read_presence(buf)? {
        buf.read_var_int()?
    } else {
        -1
    };
    let attached_to_entity_id = read_optional_u64(buf)?;
    let _payload_type = buf.read_unsigned_var_int()?;

    Ok(CommonShapeData {
        id,
        shape_type,
        position,
        scale,
        rotation,
        total_time_left,
        maximum_render_distance,
        color,
        dimension,
        attached_to_entity_id,
    })
}

fn read_payload_v859(
    buf: &mut Bytes,
    shape_type: Option<DebugShapeType>,
    extended_text: bool,
) -> Result<DebugShapeData, ProtocolError> {
    match shape_type {
        Some(DebugShapeType::Arrow) => Ok(DebugShapeData::Arrow {
            end_position: read_optional_vec3(buf)?,
            head_length: read_optional_f32(buf)?,
            head_radius: read_optional_f32(buf)?,
            head_segments: read_optional_u8(buf)?,
        }),
        Some(DebugShapeType::Box) => Ok(DebugShapeData::Box {
            bounds: Vector3f::deserialize(buf)?,
        }),
        Some(DebugShapeType::Circle) => Ok(DebugShapeData::Circle {
            segments: read_u8(buf)?,
        }),
        Some(DebugShapeType::Line) => Ok(DebugShapeData::Line {
            end_position: Vector3f::deserialize(buf)?,
        }),
        Some(DebugShapeType::Sphere) => Ok(DebugShapeData::Sphere {
            segments: read_u8(buf)?,
        }),
        Some(DebugShapeType::Text) => {
            let text = buf.read_string()?;
            if extended_text {
                Ok(DebugShapeData::Text {
                    text,
                    use_rotation: read_bool(buf)?,
                    background_color: read_optional_color(buf)?,
                    depth_test: read_bool(buf)?,
                    show_backface: read_bool(buf)?,
                    show_text_backface: read_bool(buf)?,
                })
            } else {
                Ok(DebugShapeData::Text {
                    text,
                    use_rotation: false,
                    background_color: None,
                    depth_test: false,
                    show_backface: false,
                    show_text_backface: false,
                })
            }
        }
        Some(DebugShapeType::Cylinder) => Ok(DebugShapeData::Cylinder {
            radius_x: Vector2f::deserialize(buf)?,
            radius_z: Vector2f::deserialize(buf)?,
            height: read_f32(buf)?,
            segments: read_u8(buf)?,
        }),
        Some(DebugShapeType::Pyramid) => Ok(DebugShapeData::Pyramid {
            width: read_f32(buf)?,
            depth: read_optional_f32(buf)?,
            height: read_f32(buf)?,
        }),
        Some(DebugShapeType::Ellipsoid) => Ok(DebugShapeData::Ellipsoid {
            radii: Vector3f::deserialize(buf)?,
            segments: read_u8(buf)?,
        }),
        Some(DebugShapeType::Cone) => Ok(DebugShapeData::Cone {
            radii: Vector2f::deserialize(buf)?,
            height: read_f32(buf)?,
            segments: read_u8(buf)?,
        }),
        None => Ok(DebugShapeData::None),
    }
}

fn read_shape_v924(buf: &mut Bytes) -> Result<DebugShape, ProtocolError> {
    read_shape_v924_or_later(buf, false, false, false)
}

fn read_shape_v975(buf: &mut Bytes) -> Result<DebugShape, ProtocolError> {
    read_shape_v924_or_later(buf, true, true, false)
}

fn read_shape_v1001(buf: &mut Bytes) -> Result<DebugShape, ProtocolError> {
    read_shape_v924_or_later(buf, true, true, true)
}

fn read_shape_v924_or_later(
    buf: &mut Bytes,
    has_maximum_render_distance: bool,
    extended_text: bool,
    supports_v1001_shapes: bool,
) -> Result<DebugShape, ProtocolError> {
    let common = read_common_v924(buf, has_maximum_render_distance)?;
    if !supports_v1001_shapes
        && matches!(
            common.shape_type,
            Some(
                DebugShapeType::Cylinder
                    | DebugShapeType::Pyramid
                    | DebugShapeType::Ellipsoid
                    | DebugShapeType::Cone
            )
        )
    {
        return Err(ProtocolError::InvalidEnumValue(
            common.shape_type.unwrap() as i32,
        ));
    }
    let data = read_payload_v859(buf, common.shape_type, extended_text)?;
    Ok(DebugShape {
        id: common.id,
        dimension: common.dimension,
        shape_type: common.shape_type,
        position: common.position,
        scale: common.scale,
        rotation: common.rotation,
        total_time_left: common.total_time_left,
        color: common.color,
        attached_to_entity_id: common.attached_to_entity_id,
        maximum_render_distance: common.maximum_render_distance,
        data,
    })
}

// Helper functions for optional values

fn read_presence(buf: &mut Bytes) -> Result<bool, ProtocolError> {
    Ok(read_u8(buf)? != 0)
}

fn read_optional_shape_type(
    buf: &mut Bytes,
) -> Result<Option<DebugShapeType>, ProtocolError> {
    read_optional_u8(buf)?
        .map(|ordinal| {
            DebugShapeType::from_ordinal(ordinal)
                .ok_or(ProtocolError::InvalidEnumValue(ordinal as i32))
        })
        .transpose()
}

fn read_bool(buf: &mut Bytes) -> Result<bool, ProtocolError> {
    read_presence(buf)
}

fn read_u8(buf: &mut Bytes) -> Result<u8, ProtocolError> {
    if !buf.has_remaining() {
        return Err(ProtocolError::BufferUnderflow);
    }
    Ok(buf.get_u8())
}

fn read_f32(buf: &mut Bytes) -> Result<f32, ProtocolError> {
    if buf.remaining() < 4 {
        return Err(ProtocolError::BufferUnderflow);
    }
    Ok(buf.get_f32_le())
}

fn write_optional_u64(buf: &mut BytesMut, opt: Option<u64>) {
    if let Some(value) = opt {
        buf.put_u8(1);
        buf.write_unsigned_var_long(value);
    } else {
        buf.put_u8(0);
    }
}

fn read_optional_u64(buf: &mut Bytes) -> Result<Option<u64>, ProtocolError> {
    if read_presence(buf)? {
        Ok(Some(buf.read_unsigned_var_long()?))
    } else {
        Ok(None)
    }
}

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

fn read_optional_opaque_color(buf: &mut Bytes) -> Result<Option<Color>, ProtocolError> {
    Ok(read_optional_color(buf)?.map(|color| Color(color.0 | 0xff00_0000)))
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
                use_rotation: false,
                background_color: None,
                depth_test: false,
                show_backface: false,
                show_text_backface: false,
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
        if let DebugShapeData::Text { text, .. } = &decoded.shapes[0].data {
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
                use_rotation: false,
                background_color: None,
                depth_test: false,
                show_backface: false,
                show_text_backface: false,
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
        assert_eq!(
            DebugDrawerPacket::default().packet_type(),
            BedrockPacketType::DebugDrawer
        );
    }

    #[test]
    fn test_v924_attached_entity_boundary() {
        let packet = DebugDrawerPacket {
            shapes: vec![DebugShape {
                id: 924,
                dimension: -1,
                shape_type: Some(DebugShapeType::Sphere),
                attached_to_entity_id: Some(0x1234),
                data: DebugShapeData::Sphere { segments: 16 },
                ..Default::default()
            }],
        };

        let mut encoded = BytesMut::new();
        packet.serialize(&mut encoded, 924).unwrap();
        let decoded = DebugDrawerPacket::deserialize(&mut encoded.freeze(), 924).unwrap();
        assert_eq!(decoded.shapes[0].dimension, -1);
        assert_eq!(decoded.shapes[0].attached_to_entity_id, Some(0x1234));
        assert_eq!(decoded.shapes[0].maximum_render_distance, None);
    }

    #[test]
    fn test_v975_text_boundary() {
        let packet = DebugDrawerPacket {
            shapes: vec![DebugShape {
                id: 975,
                dimension: 2,
                shape_type: Some(DebugShapeType::Text),
                maximum_render_distance: Some(64.5),
                data: DebugShapeData::Text {
                    text: "26.2".to_owned(),
                    use_rotation: true,
                    background_color: Some(Color::new(10, 20, 30, 40)),
                    depth_test: true,
                    show_backface: false,
                    show_text_backface: true,
                },
                ..Default::default()
            }],
        };

        let mut encoded = BytesMut::new();
        packet.serialize(&mut encoded, 975).unwrap();
        let decoded = DebugDrawerPacket::deserialize(&mut encoded.freeze(), 975).unwrap();
        assert_eq!(decoded.shapes[0].maximum_render_distance, Some(64.5));
        match &decoded.shapes[0].data {
            DebugShapeData::Text {
                text,
                use_rotation,
                background_color,
                depth_test,
                show_backface,
                show_text_backface,
            } => {
                assert_eq!(text, "26.2");
                assert!(*use_rotation);
                assert_eq!(*background_color, Some(Color::new(10, 20, 30, 40)));
                assert!(*depth_test);
                assert!(!*show_backface);
                assert!(*show_text_backface);
            }
            other => panic!("expected text shape, got {other:?}"),
        }
    }

    #[test]
    fn test_v1001_new_shapes_boundary() {
        let packet = DebugDrawerPacket {
            shapes: vec![
                DebugShape {
                    id: 1,
                    shape_type: Some(DebugShapeType::Cylinder),
                    data: DebugShapeData::Cylinder {
                        radius_x: Vector2f::new(1.0, 2.0),
                        radius_z: Vector2f::new(3.0, 4.0),
                        height: 5.0,
                        segments: 6,
                    },
                    ..Default::default()
                },
                DebugShape {
                    id: 2,
                    shape_type: Some(DebugShapeType::Pyramid),
                    data: DebugShapeData::Pyramid {
                        width: 7.0,
                        depth: Some(8.0),
                        height: 9.0,
                    },
                    ..Default::default()
                },
                DebugShape {
                    id: 3,
                    shape_type: Some(DebugShapeType::Ellipsoid),
                    data: DebugShapeData::Ellipsoid {
                        radii: Vector3f::new(10.0, 11.0, 12.0),
                        segments: 13,
                    },
                    ..Default::default()
                },
                DebugShape {
                    id: 4,
                    shape_type: Some(DebugShapeType::Cone),
                    data: DebugShapeData::Cone {
                        radii: Vector2f::new(14.0, 15.0),
                        height: 16.0,
                        segments: 17,
                    },
                    ..Default::default()
                },
            ],
        };

        let mut encoded = BytesMut::new();
        packet.serialize(&mut encoded, 1001).unwrap();
        let decoded = DebugDrawerPacket::deserialize(&mut encoded.freeze(), 1001).unwrap();
        assert!(matches!(decoded.shapes[0].data, DebugShapeData::Cylinder { .. }));
        assert!(matches!(decoded.shapes[1].data, DebugShapeData::Pyramid { .. }));
        assert!(matches!(decoded.shapes[2].data, DebugShapeData::Ellipsoid { .. }));
        assert!(matches!(decoded.shapes[3].data, DebugShapeData::Cone { .. }));
    }
}
