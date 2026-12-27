//! Variable-length integer encoding
//!
//! Ported from: org/cloudburstmc/protocol/common/util/VarInts.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/common/src/main/java/org/cloudburstmc/protocol/common/util/VarInts.java

use bytes::{Buf, BufMut};

use super::{ProtocolError, ProtocolResult};
use crate::wire::{check_len, limits};

/// Extension trait for reading VarInts from a buffer
pub trait VarIntRead: Buf {
    /// Read the Y coordinate of a block position. See [`VarIntWrite::write_block_y`].
    ///
    /// Ported from: `BaseBedrockCodecHelper.readBlockPosition` / `BedrockCodecHelper_v944`.
    fn read_block_y(&mut self, version: i32) -> Result<i32, ProtocolError> {
        if version >= 944 {
            self.read_var_int()
        } else {
            Ok(self.read_unsigned_var_int()? as i32)
        }
    }

    /// Read a signed VarInt (zigzag encoded)
    fn read_var_int(&mut self) -> ProtocolResult<i32> {
        let unsigned = self.read_unsigned_var_int()?;
        // Zigzag decode
        Ok(((unsigned >> 1) as i32) ^ (-((unsigned & 1) as i32)))
    }

    /// Read an unsigned VarInt
    fn read_unsigned_var_int(&mut self) -> ProtocolResult<u32> {
        let mut value: u32 = 0;
        let mut shift = 0;

        loop {
            if !self.has_remaining() {
                return Err(ProtocolError::BufferUnderflow);
            }

            let byte = self.get_u8();
            value |= ((byte & 0x7F) as u32) << shift;

            if byte & 0x80 == 0 {
                break;
            }

            shift += 7;
            if shift >= 35 {
                return Err(ProtocolError::VarIntTooLarge);
            }
        }

        Ok(value)
    }

    /// Read an unsigned VarLong
    fn read_unsigned_var_long(&mut self) -> ProtocolResult<u64> {
        let mut value: u64 = 0;
        let mut shift = 0;

        loop {
            if !self.has_remaining() {
                return Err(ProtocolError::BufferUnderflow);
            }

            let byte = self.get_u8();
            value |= ((byte & 0x7F) as u64) << shift;

            if byte & 0x80 == 0 {
                break;
            }

            shift += 7;
            if shift >= 70 {
                return Err(ProtocolError::VarIntTooLarge);
            }
        }

        Ok(value)
    }

    /// Read a signed VarLong (zigzag encoded)
    fn read_var_long(&mut self) -> ProtocolResult<i64> {
        let unsigned = self.read_unsigned_var_long()?;
        // Zigzag decode
        Ok(((unsigned >> 1) as i64) ^ (-((unsigned & 1) as i64)))
    }

    /// Read a length-prefixed string of at most `EncodingSettings.maxStringLength` bytes
    fn read_string(&mut self) -> ProtocolResult<String> {
        self.read_string_max(limits::STRING)
    }

    /// `BaseBedrockCodecHelper.readStringMaxLen`. Like Java's decoder it replaces broken UTF-8.
    fn read_string_max(&mut self, max: usize) -> ProtocolResult<String> {
        let bytes = self.read_byte_array_max(max)?;
        Ok(String::from_utf8(bytes).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned()))
    }

    /// Read a little-endian f32
    fn read_float_le(&mut self) -> ProtocolResult<f32> {
        if self.remaining() < 4 {
            return Err(ProtocolError::BufferUnderflow);
        }
        Ok(self.get_f32_le())
    }

    fn read_u16_le(&mut self) -> ProtocolResult<u16> {
        if self.remaining() < 2 {
            Err(ProtocolError::BufferUnderflow)
        } else {
            Ok(self.get_u16_le())
        }
    }

    fn read_i16_le(&mut self) -> ProtocolResult<i16> {
        if self.remaining() < 2 {
            Err(ProtocolError::BufferUnderflow)
        } else {
            Ok(self.get_i16_le())
        }
    }

    fn read_i32_le(&mut self) -> ProtocolResult<i32> {
        if self.remaining() < 4 {
            Err(ProtocolError::BufferUnderflow)
        } else {
            Ok(self.get_i32_le())
        }
    }

    /// Read a boolean (single byte, 0 = false, non-zero = true)
    fn read_bool(&mut self) -> ProtocolResult<bool> {
        if !self.has_remaining() {
            return Err(ProtocolError::BufferUnderflow);
        }
        Ok(self.get_u8() != 0)
    }

    /// Read a single unsigned byte
    fn read_u8(&mut self) -> ProtocolResult<u8> {
        if !self.has_remaining() {
            return Err(ProtocolError::BufferUnderflow);
        }
        Ok(self.get_u8())
    }

    /// Read a single signed byte
    fn read_i8(&mut self) -> ProtocolResult<i8> {
        if !self.has_remaining() {
            return Err(ProtocolError::BufferUnderflow);
        }
        Ok(self.get_i8())
    }

    /// Read a little-endian i64
    fn read_i64_le(&mut self) -> ProtocolResult<i64> {
        if self.remaining() < 8 {
            return Err(ProtocolError::BufferUnderflow);
        }
        Ok(self.get_i64_le())
    }

    /// Read a UUID as two little-endian i64s (Bedrock format)
    fn read_uuid(&mut self) -> ProtocolResult<uuid::Uuid> {
        let most_sig_bits = self.read_i64_le()? as u64;
        let least_sig_bits = self.read_i64_le()? as u64;
        Ok(uuid::Uuid::from_u64_pair(most_sig_bits, least_sig_bits))
    }

    /// Read a length-prefixed byte array of at most `EncodingSettings.maxByteArraySize` bytes
    fn read_byte_array(&mut self) -> ProtocolResult<Vec<u8>> {
        self.read_byte_array_max(limits::BYTE_ARRAY)
    }

    /// `BaseBedrockCodecHelper.readByteArray(buffer, maxLength)`
    fn read_byte_array_max(&mut self, max: usize) -> ProtocolResult<Vec<u8>> {
        let len = check_len(self.read_unsigned_var_int()? as usize, max)?;
        if self.remaining() < len {
            return Err(ProtocolError::BufferUnderflow);
        }

        let mut bytes = vec![0u8; len];
        self.copy_to_slice(&mut bytes);
        Ok(bytes)
    }
}

/// Extension trait for writing VarInts to a buffer
pub trait VarIntWrite: BufMut {
    /// Write the Y coordinate of a block position.
    ///
    /// Ported from: `BaseBedrockCodecHelper.writeBlockPosition` and its override in
    /// `BedrockCodecHelper_v944`, which changed Y from an unsigned to a signed VarInt.
    fn write_block_y(&mut self, y: i32, version: i32) {
        if version >= 944 {
            self.write_var_int(y);
        } else {
            self.write_unsigned_var_int(y as u32);
        }
    }

    /// Write a signed VarInt (zigzag encoded)
    fn write_var_int(&mut self, value: i32) {
        // Zigzag encode
        let unsigned = ((value << 1) ^ (value >> 31)) as u32;
        self.write_unsigned_var_int(unsigned);
    }

    /// Write an unsigned VarInt
    fn write_unsigned_var_int(&mut self, mut value: u32) {
        loop {
            let mut byte = (value & 0x7F) as u8;
            value >>= 7;

            if value != 0 {
                byte |= 0x80;
            }

            self.put_u8(byte);

            if value == 0 {
                break;
            }
        }
    }

    /// Write an unsigned VarLong
    fn write_unsigned_var_long(&mut self, mut value: u64) {
        loop {
            let mut byte = (value & 0x7F) as u8;
            value >>= 7;

            if value != 0 {
                byte |= 0x80;
            }

            self.put_u8(byte);

            if value == 0 {
                break;
            }
        }
    }

    /// Write a signed VarLong (zigzag encoded)
    fn write_var_long(&mut self, value: i64) {
        // Zigzag encode
        let unsigned = ((value << 1) ^ (value >> 63)) as u64;
        self.write_unsigned_var_long(unsigned);
    }

    /// Write a length-prefixed string
    fn write_string(&mut self, value: &str) {
        self.write_unsigned_var_int(value.len() as u32);
        self.put_slice(value.as_bytes());
    }

    /// Write a little-endian f32
    fn write_float_le(&mut self, value: f32) {
        self.put_f32_le(value);
    }

    /// Write a boolean (single byte, false = 0, true = 1)
    fn write_bool(&mut self, value: bool) {
        self.put_u8(if value { 1 } else { 0 });
    }

    /// Write a single unsigned byte
    fn write_u8(&mut self, value: u8) {
        self.put_u8(value);
    }

    /// Write a single signed byte
    fn write_i8(&mut self, value: i8) {
        self.put_i8(value);
    }

    /// Write a little-endian i64
    fn write_i64_le(&mut self, value: i64) {
        self.put_i64_le(value);
    }

    /// Write a UUID as two little-endian i64s (Bedrock format)
    fn write_uuid(&mut self, value: &uuid::Uuid) {
        let (most_sig_bits, least_sig_bits) = value.as_u64_pair();
        self.write_i64_le(most_sig_bits as i64);
        self.write_i64_le(least_sig_bits as i64);
    }

    /// Write a length-prefixed byte array
    fn write_byte_array(&mut self, value: &[u8]) {
        self.write_unsigned_var_int(value.len() as u32);
        self.put_slice(value);
    }
}

// Implement for all types that implement Buf/BufMut
impl<T: Buf> VarIntRead for T {}
impl<T: BufMut> VarIntWrite for T {}

#[cfg(test)]
mod tests {
    use super::*;
    use bytes::BytesMut;

    #[test]
    fn test_unsigned_var_int_roundtrip() {
        let values = [0u32, 1, 127, 128, 255, 16383, 16384, u32::MAX];

        for &value in &values {
            let mut buf = BytesMut::new();
            buf.write_unsigned_var_int(value);

            let mut reader = buf.freeze();
            let read_value = reader.read_unsigned_var_int().unwrap();

            assert_eq!(value, read_value, "Failed for value {value}");
        }
    }

    #[test]
    fn test_signed_var_int_roundtrip() {
        let values = [0i32, 1, -1, 127, -128, i32::MAX, i32::MIN];

        for &value in &values {
            let mut buf = BytesMut::new();
            buf.write_var_int(value);

            let mut reader = buf.freeze();
            let read_value = reader.read_var_int().unwrap();

            assert_eq!(value, read_value, "Failed for value {value}");
        }
    }

    #[test]
    fn test_string_roundtrip() {
        let values = ["", "hello", "hello world!", "🎮 Minecraft"];

        for value in values {
            let mut buf = BytesMut::new();
            buf.write_string(value);

            let mut reader = buf.freeze();
            let read_value = reader.read_string().unwrap();

            assert_eq!(value, read_value);
        }
    }
}
