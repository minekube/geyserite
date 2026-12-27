//! The bytes of a message as Minecraft writes them
//!
//! Extensions name these types in their messages, so they are here and not in the core.
//!
//! Ported from: org/geysermc/geyser/network/message/ByteBufCodec.java
//! Ported from: org/geysermc/geyser/network/message/ByteBufCodecLE.java
//! Ported from: org/geysermc/geyser/network/message/ByteBufMessageBuffer.java
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/network/message

use std::borrow::Borrow;

use bytes::{Buf, BufMut, BytesMut};
use uuid::Uuid;

use super::{DataType, MessageBuffer, MessageCodec};
use crate::network::BoxError;

/// Java Edition writes numbers with the high byte first, and Bedrock Edition with the low byte first
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ByteBufCodec {
    little_endian: bool,
}

impl ByteBufCodec {
    pub const INSTANCE: Self = Self { little_endian: false };
    pub const INSTANCE_LE: Self = Self { little_endian: true };
}

#[derive(Debug, Clone)]
pub struct ByteBufMessageBuffer {
    codec: ByteBufCodec,
    buffer: BytesMut,
}

impl ByteBufMessageBuffer {
    /// The bytes themselves, for what no [`DataType`] can read
    pub fn buffer(&mut self) -> &mut BytesMut {
        &mut self.buffer
    }

    fn need(&mut self, bytes: usize) -> Result<&mut BytesMut, BoxError> {
        let remaining = self.buffer.len();
        if remaining < bytes {
            return Err(format!("The message needs {bytes} more bytes, but only {remaining} are left").into());
        }
        Ok(&mut self.buffer)
    }

    /// `VarInts.decodeUnsigned` of Cloudburst Protocol
    fn read_unsigned(&mut self, max_bytes: u32) -> Result<u64, BoxError> {
        let mut value = 0;
        for index in 0..max_bytes {
            let byte = self.need(1)?.get_u8();
            value |= u64::from(byte & 0x7F) << (index * 7);
            if byte & 0x80 == 0 {
                return Ok(value);
            }
        }
        Err("The received VarInt is too long".into())
    }

    fn write_unsigned(&mut self, mut value: u64) {
        while value > 0x7F {
            self.buffer.put_u8(value as u8 | 0x80);
            value >>= 7;
        }
        self.buffer.put_u8(value as u8);
    }

    fn read_text(&mut self, max_length: Option<usize>) -> Result<String, BoxError> {
        let size = self.read_unsigned(5)? as u32 as usize;
        let remaining = self.buffer.len();
        if size > remaining {
            return Err(format!(
                "The received string length ({size}) exceeds the remaining buffer ({remaining} bytes)"
            )
            .into());
        }
        if let Some(max_bytes) = max_length.map(|length| length.saturating_mul(3)).filter(|max| size > *max) {
            return Err(format!(
                "The received encoded string buffer length is longer than maximum allowed ({size} > {max_bytes})"
            )
            .into());
        }
        let text = String::from_utf8_lossy(&self.buffer.split_to(size)).into_owned();
        if let Some(max_length) = max_length {
            let length = text.encode_utf16().count();
            if length > max_length {
                return Err(format!(
                    "The received string length is longer than maximum allowed ({length} > {max_length})"
                )
                .into());
            }
        }
        Ok(text)
    }
}

impl MessageBuffer for ByteBufMessageBuffer {
    fn read<D: DataType>(&mut self, data_type: &D) -> Result<D::Value, BoxError> {
        let codec = self.codec;
        data_type.read(&codec, self)
    }

    fn write<D: DataType>(&mut self, data_type: &D, value: impl Borrow<D::Value>) {
        let codec = self.codec;
        data_type.write(&codec, self, value.borrow());
    }

    fn serialize(&mut self) -> Vec<u8> {
        self.buffer.split().to_vec()
    }

    fn length(&self) -> usize {
        self.buffer.len()
    }
}

macro_rules! numbers {
    ($($read:ident, $write:ident, $value:ty, $get:ident, $get_le:ident, $put:ident, $put_le:ident;)*) => {$(
        fn $read(&self, buffer: &mut ByteBufMessageBuffer) -> Result<$value, BoxError> {
            let bytes = buffer.need(size_of::<$value>())?;
            Ok(if self.little_endian { bytes.$get_le() } else { bytes.$get() })
        }

        fn $write(&self, buffer: &mut ByteBufMessageBuffer, value: $value) {
            if self.little_endian { buffer.buffer.$put_le(value) } else { buffer.buffer.$put(value) }
        }
    )*};
}

impl MessageCodec<ByteBufMessageBuffer> for ByteBufCodec {
    numbers! {
        read_short, write_short, i16, get_i16, get_i16_le, put_i16, put_i16_le;
        read_int, write_int, i32, get_i32, get_i32_le, put_i32, put_i32_le;
        read_float, write_float, f32, get_f32, get_f32_le, put_f32, put_f32_le;
        read_double, write_double, f64, get_f64, get_f64_le, put_f64, put_f64_le;
        read_long, write_long, i64, get_i64, get_i64_le, put_i64, put_i64_le;
    }

    fn read_boolean(&self, buffer: &mut ByteBufMessageBuffer) -> Result<bool, BoxError> {
        Ok(self.read_byte(buffer)? != 0)
    }

    fn read_byte(&self, buffer: &mut ByteBufMessageBuffer) -> Result<i8, BoxError> {
        Ok(buffer.need(1)?.get_i8())
    }

    fn read_var_int(&self, buffer: &mut ByteBufMessageBuffer) -> Result<i32, BoxError> {
        let value = self.read_unsigned_var_int(buffer)?;
        Ok((value >> 1) as i32 ^ -((value & 1) as i32))
    }

    fn read_unsigned_var_int(&self, buffer: &mut ByteBufMessageBuffer) -> Result<u32, BoxError> {
        Ok(buffer.read_unsigned(5)? as u32)
    }

    fn read_var_long(&self, buffer: &mut ByteBufMessageBuffer) -> Result<i64, BoxError> {
        let value = self.read_unsigned_var_long(buffer)?;
        Ok((value >> 1) as i64 ^ -((value & 1) as i64))
    }

    fn read_unsigned_var_long(&self, buffer: &mut ByteBufMessageBuffer) -> Result<u64, BoxError> {
        buffer.read_unsigned(10)
    }

    fn read_string(&self, buffer: &mut ByteBufMessageBuffer) -> Result<String, BoxError> {
        buffer.read_text(None)
    }

    fn read_string_max(&self, buffer: &mut ByteBufMessageBuffer, max_length: usize) -> Result<String, BoxError> {
        buffer.read_text(Some(max_length))
    }

    fn read_uuid(&self, buffer: &mut ByteBufMessageBuffer) -> Result<Uuid, BoxError> {
        let (most, least) = (self.read_long(buffer)?, self.read_long(buffer)?);
        Ok(Uuid::from_u64_pair(most as u64, least as u64))
    }

    fn write_boolean(&self, buffer: &mut ByteBufMessageBuffer, value: bool) {
        buffer.buffer.put_u8(value.into());
    }

    fn write_byte(&self, buffer: &mut ByteBufMessageBuffer, value: i8) {
        buffer.buffer.put_i8(value);
    }

    fn write_var_int(&self, buffer: &mut ByteBufMessageBuffer, value: i32) {
        self.write_unsigned_var_int(buffer, ((value << 1) ^ (value >> 31)) as u32);
    }

    fn write_unsigned_var_int(&self, buffer: &mut ByteBufMessageBuffer, value: u32) {
        buffer.write_unsigned(value.into());
    }

    fn write_var_long(&self, buffer: &mut ByteBufMessageBuffer, value: i64) {
        self.write_unsigned_var_long(buffer, ((value << 1) ^ (value >> 63)) as u64);
    }

    fn write_unsigned_var_long(&self, buffer: &mut ByteBufMessageBuffer, value: u64) {
        buffer.write_unsigned(value);
    }

    fn write_string(&self, buffer: &mut ByteBufMessageBuffer, value: &str) {
        self.write_unsigned_var_int(buffer, value.len() as u32);
        buffer.buffer.put_slice(value.as_bytes());
    }

    fn write_uuid(&self, buffer: &mut ByteBufMessageBuffer, value: Uuid) {
        let (most, least) = value.as_u64_pair();
        self.write_long(buffer, most as i64);
        self.write_long(buffer, least as i64);
    }

    fn create_buffer(&self) -> ByteBufMessageBuffer {
        ByteBufMessageBuffer { codec: *self, buffer: BytesMut::new() }
    }

    fn create_buffer_of(&self, data: &[u8]) -> ByteBufMessageBuffer {
        ByteBufMessageBuffer { codec: *self, buffer: BytesMut::from(data) }
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use super::*;

    fn written<D: DataType>(codec: ByteBufCodec, data_type: D, value: D::Value) -> Vec<u8> {
        let mut buffer = codec.create_buffer();
        buffer.write(&data_type, value);
        buffer.serialize()
    }

    #[test]
    fn numbers_are_written_as_the_edition_does() {
        let (java, bedrock) = (ByteBufCodec::INSTANCE, ByteBufCodec::INSTANCE_LE);
        assert_eq!(written(java, INT, 0x0102_0304), [1, 2, 3, 4]);
        assert_eq!(written(bedrock, INT, 0x0102_0304), [4, 3, 2, 1]);
        assert_eq!(written(java, SHORT, 1), [0, 1]);
        assert_eq!(written(bedrock, FLOAT, 1.0), [0, 0, 0x80, 0x3F]);
        let uuid = ::uuid::Uuid::from_u64_pair(1, 2);
        assert_eq!(written(java, UUID, uuid), [0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 2]);
        assert_eq!(written(bedrock, UUID, uuid), [1, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0]);
        for codec in [java, bedrock] {
            assert_eq!(written(codec, VAR_INT, -1), [1]);
            assert_eq!(written(codec, UNSIGNED_VAR_INT, 300), [0xAC, 2]);
            assert_eq!(written(codec, STRING, "é".to_owned()), [2, 0xC3, 0xA9]);
        }
    }

    #[test]
    fn everything_reads_back() {
        for codec in [ByteBufCodec::INSTANCE, ByteBufCodec::INSTANCE_LE] {
            let mut buffer = codec.create_buffer();
            buffer.write(&BOOLEAN, true);
            buffer.write(&BYTE, -5);
            buffer.write(&DOUBLE, 0.5);
            buffer.write(&LONG, i64::MIN);
            buffer.write(&VAR_INT, i32::MIN);
            buffer.write(&UNSIGNED_VAR_INT, u32::MAX);
            buffer.write(&VAR_LONG, i64::MIN);
            buffer.write(&UNSIGNED_VAR_LONG, u64::MAX);
            buffer.write(&list(optional(STRING)), vec![Some("a".to_owned()), None]);

            let data = buffer.serialize();
            assert_eq!(buffer.length(), 0);
            let mut buffer = codec.create_buffer_of(&data);
            assert!(buffer.read(&BOOLEAN).unwrap());
            assert_eq!(buffer.read(&BYTE).unwrap(), -5);
            assert_eq!(buffer.read(&DOUBLE).unwrap(), 0.5);
            assert_eq!(buffer.read(&LONG).unwrap(), i64::MIN);
            assert_eq!(buffer.read(&VAR_INT).unwrap(), i32::MIN);
            assert_eq!(buffer.read(&UNSIGNED_VAR_INT).unwrap(), u32::MAX);
            assert_eq!(buffer.read(&VAR_LONG).unwrap(), i64::MIN);
            assert_eq!(buffer.read(&UNSIGNED_VAR_LONG).unwrap(), u64::MAX);
            assert_eq!(buffer.read(&list(optional(STRING))).unwrap(), [Some("a".to_owned()), None]);
            assert_eq!(buffer.length(), 0);
        }
    }

    /// `MessageDispatchTest.stringLengthPrefixBeyondBufferIsRejected`
    #[test]
    fn a_length_beyond_the_buffer_is_an_error() {
        let claims = || {
            let mut buffer = ByteBufCodec::INSTANCE.create_buffer();
            buffer.write(&UNSIGNED_VAR_INT, i32::MAX as u32);
            buffer
        };
        assert!(claims().read(&STRING).is_err());
        assert!(claims().read(&list(BYTE)).is_err());
        assert!(ByteBufCodec::INSTANCE.create_buffer().read(&INT).is_err());
        assert!(ByteBufCodec::INSTANCE.create_buffer_of(&[0xFF; 11]).read(&UNSIGNED_VAR_LONG).is_err());
    }

    #[test]
    fn a_limited_string_counts_like_java() {
        let read = |text: &str, max| {
            let mut buffer = ByteBufCodec::INSTANCE.create_buffer();
            buffer.write(&STRING, text.to_owned());
            ByteBufCodec::INSTANCE.read_string_max(&mut buffer, max)
        };
        assert_eq!(read("abc", 3).unwrap(), "abc");
        assert_eq!(read("\u{1F600}", 2).unwrap(), "\u{1F600}");
        assert!(read("\u{1F600}", 1).is_err());
        assert!(read("abcd", 3).is_err());
        assert!(read(&"a".repeat(10), 3).unwrap_err().to_string().contains("10 > 9"));
    }
}
