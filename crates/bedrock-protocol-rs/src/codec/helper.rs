//! BedrockCodecHelper - Common serialization operations
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/codec/BedrockCodecHelper.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/codec/BedrockCodecHelper.java

use bytes::{Buf, BufMut, Bytes, BytesMut};

use crate::types::{ProtocolResult, VarIntRead, VarIntWrite};

/// Helper for common codec operations
///
/// This is passed to serializers to provide common read/write operations.
/// Version-specific helpers can extend this with additional functionality.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/codec/BedrockCodecHelper.java
#[derive(Debug, Clone, Default)]
pub struct BedrockCodecHelper {
    /// The protocol version this helper is associated with
    protocol_version: i32,
    // CloudburstMC's helper holds entity data type maps, game rule types, etc.
    // These are handled by the individual packet serializers in our Rust port,
    // using the version parameter passed to serialize/deserialize methods.
}

impl BedrockCodecHelper {
    /// Create a new helper
    pub fn new() -> Self {
        Self {
            protocol_version: 0,
        }
    }

    /// Create a new helper with a specific protocol version
    pub fn with_version(protocol_version: i32) -> Self {
        Self { protocol_version }
    }

    /// Get the protocol version
    pub fn protocol_version(&self) -> i32 {
        self.protocol_version
    }

    /// Set the protocol version
    pub fn set_protocol_version(&mut self, version: i32) {
        self.protocol_version = version;
    }

    // ========== Read operations ==========

    /// Read a length-prefixed string
    pub fn read_string(&self, buf: &mut Bytes) -> ProtocolResult<String> {
        buf.read_string()
    }

    /// Read a signed VarInt
    pub fn read_var_int(&self, buf: &mut Bytes) -> ProtocolResult<i32> {
        buf.read_var_int()
    }

    /// Read an unsigned VarInt
    pub fn read_unsigned_var_int(&self, buf: &mut Bytes) -> ProtocolResult<u32> {
        buf.read_unsigned_var_int()
    }

    /// Read an unsigned VarLong
    pub fn read_unsigned_var_long(&self, buf: &mut Bytes) -> ProtocolResult<u64> {
        buf.read_unsigned_var_long()
    }

    /// Read a little-endian float
    pub fn read_float_le(&self, buf: &mut Bytes) -> ProtocolResult<f32> {
        buf.read_float_le()
    }

    /// Read a boolean
    pub fn read_bool(&self, buf: &mut Bytes) -> ProtocolResult<bool> {
        if !buf.has_remaining() {
            return Err(crate::types::ProtocolError::BufferUnderflow);
        }
        Ok(buf.get_u8() != 0)
    }

    /// Read an unsigned byte
    pub fn read_u8(&self, buf: &mut Bytes) -> ProtocolResult<u8> {
        if !buf.has_remaining() {
            return Err(crate::types::ProtocolError::BufferUnderflow);
        }
        Ok(buf.get_u8())
    }

    /// Read an array with a callback
    pub fn read_array<T, F>(&self, buf: &mut Bytes, reader: F) -> ProtocolResult<Vec<T>>
    where
        F: Fn(&Self, &mut Bytes) -> ProtocolResult<T>,
    {
        let len = self.read_unsigned_var_int(buf)? as usize;
        let mut result = Vec::with_capacity(len);

        for _ in 0..len {
            result.push(reader(self, buf)?);
        }

        Ok(result)
    }

    // ========== Write operations ==========

    /// Write a length-prefixed string
    pub fn write_string(&self, buf: &mut BytesMut, value: &str) {
        buf.write_string(value);
    }

    /// Write a signed VarInt
    pub fn write_var_int(&self, buf: &mut BytesMut, value: i32) {
        buf.write_var_int(value);
    }

    /// Write an unsigned VarInt
    pub fn write_unsigned_var_int(&self, buf: &mut BytesMut, value: u32) {
        buf.write_unsigned_var_int(value);
    }

    /// Write an unsigned VarLong
    pub fn write_unsigned_var_long(&self, buf: &mut BytesMut, value: u64) {
        buf.write_unsigned_var_long(value);
    }

    /// Write a little-endian float
    pub fn write_float_le(&self, buf: &mut BytesMut, value: f32) {
        buf.write_float_le(value);
    }

    /// Write a boolean
    pub fn write_bool(&self, buf: &mut BytesMut, value: bool) {
        buf.put_u8(if value { 1 } else { 0 });
    }

    /// Write an unsigned byte
    pub fn write_u8(&self, buf: &mut BytesMut, value: u8) {
        buf.put_u8(value);
    }

    /// Write an array with a callback
    pub fn write_array<T, F>(&self, buf: &mut BytesMut, items: &[T], writer: F)
    where
        F: Fn(&Self, &mut BytesMut, &T),
    {
        self.write_unsigned_var_int(buf, items.len() as u32);
        for item in items {
            writer(self, buf, item);
        }
    }
}
