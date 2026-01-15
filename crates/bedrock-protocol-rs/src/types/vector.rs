//! Vector types for Bedrock protocol
//!
//! Ported from: org/cloudburstmc/math/vector/*.java
//! Link: https://github.com/CloudburstMC/math

use bytes::{Buf, BufMut, Bytes, BytesMut};
use crate::types::{ProtocolError, ProtocolResult, VarIntRead, VarIntWrite};

/// 3D vector with f32 components
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Vector3f {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vector3f {
    /// Create a new Vector3f
    pub fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    /// Zero vector (0, 0, 0)
    pub fn zero() -> Self {
        Self::new(0.0, 0.0, 0.0)
    }

    /// Unit X vector (1, 0, 0)
    pub fn unit_x() -> Self {
        Self::new(1.0, 0.0, 0.0)
    }

    /// Unit Y vector (0, 1, 0)
    pub fn unit_y() -> Self {
        Self::new(0.0, 1.0, 0.0)
    }

    /// Unit Z vector (0, 0, 1)
    pub fn unit_z() -> Self {
        Self::new(0.0, 0.0, 1.0)
    }

    /// Serialize as little-endian floats
    pub fn serialize(&self, buf: &mut BytesMut) {
        buf.put_f32_le(self.x);
        buf.put_f32_le(self.y);
        buf.put_f32_le(self.z);
    }

    /// Deserialize from little-endian floats
    pub fn deserialize(buf: &mut Bytes) -> ProtocolResult<Self> {
        if buf.remaining() < 12 {
            return Err(ProtocolError::BufferUnderflow);
        }
        Ok(Self {
            x: buf.get_f32_le(),
            y: buf.get_f32_le(),
            z: buf.get_f32_le(),
        })
    }
}

/// 3D vector with i32 components
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Vector3i {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl Vector3i {
    /// Create a new Vector3i
    pub fn new(x: i32, y: i32, z: i32) -> Self {
        Self { x, y, z }
    }

    /// Zero vector (0, 0, 0)
    pub fn zero() -> Self {
        Self::new(0, 0, 0)
    }

    /// Unit X vector (1, 0, 0)
    pub fn unit_x() -> Self {
        Self::new(1, 0, 0)
    }

    /// Unit Y vector (0, 1, 0)
    pub fn unit_y() -> Self {
        Self::new(0, 1, 0)
    }

    /// Unit Z vector (0, 0, 1)
    pub fn unit_z() -> Self {
        Self::new(0, 0, 1)
    }

    /// Serialize using VarInt encoding (x, y unsigned, z)
    pub fn serialize_var(&self, buf: &mut BytesMut) {
        buf.write_var_int(self.x);
        buf.write_unsigned_var_int(self.y as u32);
        buf.write_var_int(self.z);
    }

    /// Deserialize using VarInt encoding (x, y unsigned, z)
    pub fn deserialize_var(buf: &mut Bytes) -> ProtocolResult<Self> {
        let x = buf.read_var_int()?;
        let y = buf.read_unsigned_var_int()? as i32;
        let z = buf.read_var_int()?;
        Ok(Self { x, y, z })
    }

    /// Serialize as little-endian i32s
    pub fn serialize(&self, buf: &mut BytesMut) {
        buf.put_i32_le(self.x);
        buf.put_i32_le(self.y);
        buf.put_i32_le(self.z);
    }

    /// Deserialize from little-endian i32s
    pub fn deserialize(buf: &mut Bytes) -> ProtocolResult<Self> {
        if buf.remaining() < 12 {
            return Err(ProtocolError::BufferUnderflow);
        }
        Ok(Self {
            x: buf.get_i32_le(),
            y: buf.get_i32_le(),
            z: buf.get_i32_le(),
        })
    }
}

/// 3D vector with f64 components
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Vector3d {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vector3d {
    /// Create a new Vector3d
    pub fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    /// Zero vector (0, 0, 0)
    pub fn zero() -> Self {
        Self::new(0.0, 0.0, 0.0)
    }

    /// Unit X vector (1, 0, 0)
    pub fn unit_x() -> Self {
        Self::new(1.0, 0.0, 0.0)
    }

    /// Unit Y vector (0, 1, 0)
    pub fn unit_y() -> Self {
        Self::new(0.0, 1.0, 0.0)
    }

    /// Unit Z vector (0, 0, 1)
    pub fn unit_z() -> Self {
        Self::new(0.0, 0.0, 1.0)
    }

    /// Serialize as little-endian f64s
    pub fn serialize(&self, buf: &mut BytesMut) {
        buf.put_f64_le(self.x);
        buf.put_f64_le(self.y);
        buf.put_f64_le(self.z);
    }

    /// Deserialize from little-endian f64s
    pub fn deserialize(buf: &mut Bytes) -> ProtocolResult<Self> {
        if buf.remaining() < 24 {
            return Err(ProtocolError::BufferUnderflow);
        }
        Ok(Self {
            x: buf.get_f64_le(),
            y: buf.get_f64_le(),
            z: buf.get_f64_le(),
        })
    }
}

/// 2D vector with f32 components
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Vector2f {
    pub x: f32,
    pub y: f32,
}

impl Vector2f {
    /// Create a new Vector2f
    pub fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    /// Zero vector (0, 0)
    pub fn zero() -> Self {
        Self::new(0.0, 0.0)
    }

    /// Unit X vector (1, 0)
    pub fn unit_x() -> Self {
        Self::new(1.0, 0.0)
    }

    /// Unit Y vector (0, 1)
    pub fn unit_y() -> Self {
        Self::new(0.0, 1.0)
    }

    /// Serialize as little-endian floats
    pub fn serialize(&self, buf: &mut BytesMut) {
        buf.put_f32_le(self.x);
        buf.put_f32_le(self.y);
    }

    /// Deserialize from little-endian floats
    pub fn deserialize(buf: &mut Bytes) -> ProtocolResult<Self> {
        if buf.remaining() < 8 {
            return Err(ProtocolError::BufferUnderflow);
        }
        Ok(Self {
            x: buf.get_f32_le(),
            y: buf.get_f32_le(),
        })
    }
}

/// 2D vector with i32 components
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Vector2i {
    pub x: i32,
    pub y: i32,
}

// Type aliases for backwards compatibility
pub type Vec3 = Vector3f;
pub type Vec3i = Vector3i;
pub type Vec3d = Vector3d;
pub type Vec2 = Vector2f;
pub type Vec2i = Vector2i;

impl Vector2i {
    /// Create a new Vector2i
    pub fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }

    /// Zero vector (0, 0)
    pub fn zero() -> Self {
        Self::new(0, 0)
    }

    /// Unit X vector (1, 0)
    pub fn unit_x() -> Self {
        Self::new(1, 0)
    }

    /// Unit Y vector (0, 1)
    pub fn unit_y() -> Self {
        Self::new(0, 1)
    }

    /// Serialize using VarInt encoding
    pub fn serialize_var(&self, buf: &mut BytesMut) {
        buf.write_var_int(self.x);
        buf.write_var_int(self.y);
    }

    /// Deserialize using VarInt encoding
    pub fn deserialize_var(buf: &mut Bytes) -> ProtocolResult<Self> {
        let x = buf.read_var_int()?;
        let y = buf.read_var_int()?;
        Ok(Self { x, y })
    }

    /// Serialize as little-endian i32s
    pub fn serialize(&self, buf: &mut BytesMut) {
        buf.put_i32_le(self.x);
        buf.put_i32_le(self.y);
    }

    /// Deserialize from little-endian i32s
    pub fn deserialize(buf: &mut Bytes) -> ProtocolResult<Self> {
        if buf.remaining() < 8 {
            return Err(ProtocolError::BufferUnderflow);
        }
        Ok(Self {
            x: buf.get_i32_le(),
            y: buf.get_i32_le(),
        })
    }
}
