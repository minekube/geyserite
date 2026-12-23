//! Vector types for Bedrock protocol
//!
//! Ported from:
//! - org/cloudburstmc/math/vector/Vector2f.java
//! - org/cloudburstmc/math/vector/Vector2i.java
//! - org/cloudburstmc/math/vector/Vector3f.java
//! - org/cloudburstmc/math/vector/Vector3i.java
//! - org/cloudburstmc/math/vector/Vector3d.java
//! - org/cloudburstmc/math/TrigMath.java
//!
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
    /// Zero vector constant
    pub const ZERO: Self = Self { x: 0.0, y: 0.0, z: 0.0 };

    /// Create a new Vector3f
    pub fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    /// Zero vector (0, 0, 0)
    pub fn zero() -> Self {
        Self::ZERO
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

    /// Get the squared length of this vector
    #[inline]
    pub fn length_squared(&self) -> f32 {
        self.x * self.x + self.y * self.y + self.z * self.z
    }

    /// Get the length of this vector
    #[inline]
    pub fn length(&self) -> f32 {
        self.length_squared().sqrt()
    }

    /// Normalize this vector (return unit length vector in same direction)
    #[inline]
    pub fn normalized(&self) -> Self {
        let len = self.length();
        if len < 1.0e-8 {
            Self::ZERO
        } else {
            Self::new(self.x / len, self.y / len, self.z / len)
        }
    }

    /// Multiply by scalar
    #[inline]
    pub fn mul_scalar(&self, s: f32) -> Self {
        Self::new(self.x * s, self.y * s, self.z * s)
    }

    /// Add another vector
    #[inline]
    pub fn add(&self, other: Self) -> Self {
        Self::new(self.x + other.x, self.y + other.y, self.z + other.z)
    }

    /// Subtract another vector
    #[inline]
    pub fn sub(&self, other: Self) -> Self {
        Self::new(self.x - other.x, self.y - other.y, self.z - other.z)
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

impl std::ops::Mul<f32> for Vector3f {
    type Output = Self;

    fn mul(self, rhs: f32) -> Self::Output {
        self.mul_scalar(rhs)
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

    /// Serialize as three signed VarInts.
    ///
    /// Ported from: `BaseBedrockCodecHelper.writeVector3i`
    pub fn serialize_var(&self, buf: &mut BytesMut) {
        buf.write_var_int(self.x);
        buf.write_var_int(self.y);
        buf.write_var_int(self.z);
    }

    /// Deserialize from three signed VarInts.
    ///
    /// Ported from: `BaseBedrockCodecHelper.readVector3i`
    pub fn deserialize_var(buf: &mut Bytes) -> ProtocolResult<Self> {
        Ok(Self {
            x: buf.read_var_int()?,
            y: buf.read_var_int()?,
            z: buf.read_var_int()?,
        })
    }

    /// Serialize as a block position, whose Y encoding depends on the version.
    ///
    /// Ported from: `BedrockCodecHelper.writeBlockPosition`
    pub fn serialize_block_position(&self, buf: &mut BytesMut, version: i32) {
        buf.write_var_int(self.x);
        buf.write_block_y(self.y, version);
        buf.write_var_int(self.z);
    }

    /// Deserialize a block position, whose Y encoding depends on the version.
    ///
    /// Ported from: `BedrockCodecHelper.readBlockPosition`
    pub fn deserialize_block_position(buf: &mut Bytes, version: i32) -> ProtocolResult<Self> {
        Ok(Self {
            x: buf.read_var_int()?,
            y: buf.read_block_y(version)?,
            z: buf.read_var_int()?,
        })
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

/// Trigonometric math utilities
///
/// Mirrors the CloudburstMC TrigMath utility class.
/// Most functions delegate to Rust's std f32/f64 methods.
pub mod trig_math {
    use std::f64::consts::PI;

    /// Degrees to radians conversion factor
    pub const DEG_TO_RAD: f64 = PI / 180.0;

    /// Radians to degrees conversion factor
    pub const RAD_TO_DEG: f64 = 180.0 / PI;

    /// Convert degrees to radians
    #[inline]
    pub fn to_radians(degrees: f64) -> f64 {
        degrees * DEG_TO_RAD
    }

    /// Convert radians to degrees
    #[inline]
    pub fn to_degrees(radians: f64) -> f64 {
        radians * RAD_TO_DEG
    }

    /// Compute the arc tangent of y/x (f32 version)
    #[inline]
    pub fn atan2_f32(y: f32, x: f32) -> f32 {
        y.atan2(x)
    }

    /// Compute the arc tangent of y/x (f64 version)
    #[inline]
    pub fn atan2(y: f64, x: f64) -> f64 {
        y.atan2(x)
    }

    /// Compute the sine (f32 version)
    #[inline]
    pub fn sin_f32(angle: f32) -> f32 {
        angle.sin()
    }

    /// Compute the sine (f64 version)
    #[inline]
    pub fn sin(angle: f64) -> f64 {
        angle.sin()
    }

    /// Compute the cosine (f32 version)
    #[inline]
    pub fn cos_f32(angle: f32) -> f32 {
        angle.cos()
    }

    /// Compute the cosine (f64 version)
    #[inline]
    pub fn cos(angle: f64) -> f64 {
        angle.cos()
    }

    /// Compute the tangent (f32 version)
    #[inline]
    pub fn tan_f32(angle: f32) -> f32 {
        angle.tan()
    }

    /// Compute the tangent (f64 version)
    #[inline]
    pub fn tan(angle: f64) -> f64 {
        angle.tan()
    }

    /// Compute the arc sine (f64 version)
    #[inline]
    pub fn asin(value: f64) -> f64 {
        value.asin()
    }

    /// Compute the arc cosine (f64 version)
    #[inline]
    pub fn acos(value: f64) -> f64 {
        value.acos()
    }

    /// Compute the square root (f32 version)
    #[inline]
    pub fn sqrt_f32(value: f32) -> f32 {
        value.sqrt()
    }

    /// Compute the square root (f64 version)
    #[inline]
    pub fn sqrt(value: f64) -> f64 {
        value.sqrt()
    }

    /// Floor a value (f32 version)
    #[inline]
    pub fn floor_f32(value: f32) -> f32 {
        value.floor()
    }

    /// Floor a value (f64 version)
    #[inline]
    pub fn floor(value: f64) -> f64 {
        value.floor()
    }

    /// Ceil a value (f32 version)
    #[inline]
    pub fn ceil_f32(value: f32) -> f32 {
        value.ceil()
    }

    /// Ceil a value (f64 version)
    #[inline]
    pub fn ceil(value: f64) -> f64 {
        value.ceil()
    }

    /// Round a value (f32 version)
    #[inline]
    pub fn round_f32(value: f32) -> f32 {
        value.round()
    }

    /// Round a value (f64 version)
    #[inline]
    pub fn round(value: f64) -> f64 {
        value.round()
    }

    /// Absolute value (f32 version)
    #[inline]
    pub fn abs_f32(value: f32) -> f32 {
        value.abs()
    }

    /// Absolute value (f64 version)
    #[inline]
    pub fn abs(value: f64) -> f64 {
        value.abs()
    }
}

/// Generic math utilities
///
/// Ported from: org/cloudburstmc/math/GenericMath.java
/// Link: https://github.com/CloudburstMC/math
///
/// Provides floor and ceil functions that return integers.
pub mod generic_math {
    /// Floor a f64 value to i32
    ///
    /// Equivalent to Java's GenericMath.floor(double)
    #[inline]
    pub fn floor(value: f64) -> i32 {
        let i = value as i32;
        if value < i as f64 {
            i - 1
        } else {
            i
        }
    }

    /// Ceil a f64 value to i32
    ///
    /// Equivalent to Java's GenericMath.ceil(double)
    #[inline]
    pub fn ceil(value: f64) -> i32 {
        let i = value as i32;
        if value > i as f64 {
            i + 1
        } else {
            i
        }
    }

    /// Floor a f32 value to i32
    #[inline]
    pub fn floor_f32(value: f32) -> i32 {
        floor(value as f64)
    }

    /// Ceil a f32 value to i32
    #[inline]
    pub fn ceil_f32(value: f32) -> i32 {
        ceil(value as f64)
    }

    /// Clamp a value between min and max
    #[inline]
    pub fn clamp<T: PartialOrd>(value: T, min: T, max: T) -> T {
        if value < min {
            min
        } else if value > max {
            max
        } else {
            value
        }
    }
}
