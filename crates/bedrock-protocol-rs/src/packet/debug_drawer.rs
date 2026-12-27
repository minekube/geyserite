//! Shapes that scripts draw into the world to debug
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/DebugDrawerPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/DebugDrawerPacket.java

use bytes::{Bytes, BytesMut};

use crate::types::{ProtocolError, ProtocolResult};
use crate::wire::prelude::*;
use crate::wire::{Codec, Opt, U32Le, VarInt, VarLong, VarUint, VarUlong};

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 328, internal = true)]
pub struct DebugDrawerPacket {
    pub shapes: Vec<DebugShape>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct DebugShape {
    pub id: u64,
    pub position: Option<Vector3f>,
    pub scale: Option<f32>,
    pub rotation: Option<Vector3f>,
    pub total_time_left: Option<f32>,
    /// Since 975
    pub maximum_render_distance: Option<f32>,
    /// ARGB
    pub color: Option<u32>,
    pub dimension: i32,
    pub attached_to_entity_id: Option<i64>,
    pub kind: Option<DebugShapeKind>,
}

/// In the order of `DebugShape.Type`
#[derive(Debug, Clone, PartialEq)]
pub enum DebugShapeKind {
    Line { end: Vector3f },
    Box { bounds: Vector3f },
    Sphere { segments: u8 },
    Circle { segments: u8 },
    Text(DebugText),
    Arrow(DebugArrow),
    // Since 1001
    Cylinder(DebugCylinder),
    Pyramid(DebugPyramid),
    Ellipsoid(DebugEllipsoid),
    Cone(DebugCone),
}

#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct DebugText {
    pub text: String,
    #[since(975)]
    pub use_rotation: bool,
    #[since(975)]
    #[wire(Opt<U32Le>)]
    pub background_color: Option<u32>,
    #[since(2193)]
    pub line_gap_height: f32,
    #[since(975)]
    pub depth_test: bool,
    #[since(975)]
    pub show_backface: bool,
    #[since(975)]
    pub show_text_backface: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct DebugArrow {
    pub end_position: Option<Vector3f>,
    pub head_length: Option<f32>,
    pub head_radius: Option<f32>,
    pub head_segments: Option<u8>,
}

#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct DebugCylinder {
    pub radius_x: Vector2f,
    pub radius_z: Vector2f,
    pub height: f32,
    pub segments: u8,
}

#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct DebugPyramid {
    pub width: f32,
    pub depth: Option<f32>,
    pub height: f32,
}

#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct DebugEllipsoid {
    pub radii: Vector3f,
    pub segments: u8,
}

#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct DebugCone {
    pub radii: Vector2f,
    pub height: f32,
    pub segments: u8,
}

impl DebugShapeKind {
    /// The ordinal of the type, and `toPayloadType`
    fn ids(&self) -> (u8, u32) {
        match self {
            Self::Line { .. } => (0, 4),
            Self::Box { .. } => (1, 3),
            Self::Sphere { .. } => (2, 5),
            Self::Circle { .. } => (3, 5),
            Self::Text(_) => (4, 2),
            Self::Arrow(_) => (5, 1),
            Self::Cylinder(_) => (6, 6),
            Self::Pyramid(_) => (7, 7),
            Self::Ellipsoid(_) => (8, 8),
            Self::Cone(_) => (9, 9),
        }
    }

    fn write(&self, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        match self {
            Self::Line { end } => end.write(buf, version),
            Self::Box { bounds } => bounds.write(buf, version),
            Self::Sphere { segments } | Self::Circle { segments } => segments.write(buf, version),
            Self::Text(text) => text.write(buf, version),
            Self::Arrow(arrow) => arrow.write(buf, version),
            Self::Cylinder(cylinder) => cylinder.write(buf, version),
            Self::Pyramid(pyramid) => pyramid.write(buf, version),
            Self::Ellipsoid(ellipsoid) => ellipsoid.write(buf, version),
            Self::Cone(cone) => cone.write(buf, version),
        }
    }

    fn read(ordinal: u8, buf: &mut Bytes, version: i32) -> ProtocolResult<Self> {
        Ok(match ordinal {
            0 => Self::Line { end: Wire::read(buf, version)? },
            1 => Self::Box { bounds: Wire::read(buf, version)? },
            2 => Self::Sphere { segments: Wire::read(buf, version)? },
            3 => Self::Circle { segments: Wire::read(buf, version)? },
            4 => Self::Text(Wire::read(buf, version)?),
            5 => Self::Arrow(Wire::read(buf, version)?),
            6 if version >= 1001 => Self::Cylinder(Wire::read(buf, version)?),
            7 if version >= 1001 => Self::Pyramid(Wire::read(buf, version)?),
            8 if version >= 1001 => Self::Ellipsoid(Wire::read(buf, version)?),
            9 if version >= 1001 => Self::Cone(Wire::read(buf, version)?),
            _ => return Err(ProtocolError::InvalidEnumValue(ordinal as i32)),
        })
    }
}

impl Wire for DebugShape {
    fn write(&self, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        let ids = self.kind.as_ref().map(DebugShapeKind::ids);
        if version < 1001 && ids.is_some_and(|(ordinal, _)| ordinal > 5) {
            return Err(ProtocolError::SerializeError(format!("version {version} doesn't have {:?}", self.kind)));
        }
        VarUlong::write(&self.id, buf, version)?;
        ids.map(|(ordinal, _)| ordinal).write(buf, version)?;
        self.position.write(buf, version)?;
        self.scale.write(buf, version)?;
        self.rotation.write(buf, version)?;
        self.total_time_left.write(buf, version)?;
        if version >= 975 {
            self.maximum_render_distance.write(buf, version)?;
        }
        Opt::<U32Le>::write(&self.color, buf, version)?;
        Opt::<VarInt>::write(&Some(self.dimension), buf, version)?;
        if version >= 975 {
            Opt::<VarLong>::write(&self.attached_to_entity_id, buf, version)?;
        } else {
            Opt::<VarUlong>::write(&self.attached_to_entity_id, buf, version)?;
        }
        VarUint::write(&ids.map_or(0, |(_, payload)| payload), buf, version)?;
        self.kind.as_ref().map_or(Ok(()), |kind| kind.write(buf, version))
    }

    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<Self> {
        let id = VarUlong::read(buf, version)?;
        let ordinal = Option::<u8>::read(buf, version)?;
        let mut shape = Self {
            id,
            position: Wire::read(buf, version)?,
            scale: Wire::read(buf, version)?,
            rotation: Wire::read(buf, version)?,
            total_time_left: Wire::read(buf, version)?,
            maximum_render_distance: if version >= 975 { Wire::read(buf, version)? } else { None },
            color: Opt::<U32Le>::read(buf, version)?,
            dimension: Opt::<VarInt>::read(buf, version)?.unwrap_or(-1),
            // Since 1001 Java reads this unsigned, but still writes it signed
            attached_to_entity_id: if version >= 975 {
                Opt::<VarLong>::read(buf, version)?
            } else {
                Opt::<VarUlong>::read(buf, version)?
            },
            kind: None,
        };
        let _payload_type: u32 = VarUint::read(buf, version)?;
        shape.kind = ordinal.map(|ordinal| DebugShapeKind::read(ordinal, buf, version)).transpose()?;
        Ok(shape)
    }
}
