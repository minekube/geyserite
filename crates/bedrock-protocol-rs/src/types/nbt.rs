//! NBT serialization utilities for Bedrock protocol
//!
//! This module provides functions to read and write raw NBT bytes for network
//! serialization. Bedrock protocol uses Little-Endian NBT format.
//!
//! For packets that need to preserve NBT data during roundtrip serialization
//! without fully parsing the NBT structure, we capture the raw bytes.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/codec/BedrockCodecHelper.java

use crate::types::ProtocolError;
use bytes::{Buf, Bytes, BytesMut};

/// Read a complete NBT compound tag from the buffer, preserving raw bytes.
///
/// This function reads an NBT compound tag and returns the raw bytes that
/// can be re-serialized exactly as received. This is efficient for packets
/// that just need to forward NBT data without modification.
///
/// Bedrock protocol uses Little-Endian NBT format with:
/// - 1 byte: tag type (10 = compound)
/// - 2 bytes LE: name length
/// - N bytes: name string
/// - Compound contents
/// - 1 byte: end tag (0)
pub fn read_nbt_compound_raw(buf: &mut Bytes) -> Result<Vec<u8>, ProtocolError> {
    if buf.remaining() < 1 {
        // Empty buffer - return empty compound
        return Ok(empty_compound());
    }

    let start_len = buf.remaining();
    let start_slice = buf.clone();

    // Read tag type
    let tag_type = buf.get_u8();

    if tag_type == 0 {
        // Just an end tag - return it
        return Ok(vec![0]);
    }

    if tag_type != 10 {
        // Not a compound tag - return just this byte
        // This handles malformed data gracefully
        return Ok(vec![tag_type]);
    }

    // Read name length (little-endian short for Bedrock NBT)
    if buf.remaining() < 2 {
        return Err(ProtocolError::DeserializeError(
            "Not enough data for NBT name length".into(),
        ));
    }
    let name_len = buf.get_u16_le() as usize;

    // Skip name
    if buf.remaining() < name_len {
        return Err(ProtocolError::DeserializeError(
            "Not enough data for NBT name".into(),
        ));
    }
    buf.advance(name_len);

    // Read compound contents until END tag (0)
    skip_compound_contents(buf)?;

    // Calculate how many bytes we consumed
    let bytes_consumed = start_len - buf.remaining();

    // Extract those bytes from the original buffer slice
    let raw_bytes = start_slice.slice(0..bytes_consumed).to_vec();

    Ok(raw_bytes)
}

/// Write an NBT compound to the buffer.
///
/// If the data is empty, writes an empty compound tag.
/// Otherwise, writes the raw bytes as-is.
pub fn write_nbt_compound_raw(buf: &mut BytesMut, data: &[u8]) {
    if data.is_empty() {
        // Write empty NBT compound
        buf.extend_from_slice(&empty_compound());
    } else {
        buf.extend_from_slice(data);
    }
}

/// Returns an empty NBT compound tag as bytes (standard LE format).
///
/// Format: tag type (10) + name length (0 as u16 LE) + end tag (0)
#[inline]
pub fn empty_compound() -> Vec<u8> {
    vec![
        10, // Compound tag type
        0, 0, // Empty name length (little-endian u16)
        0, // End tag
    ]
}

/// Write an NBT compound to the buffer in **network** format.
///
/// Network NBT uses VarInt for string lengths instead of u16 LE.
/// This is the format used by `BedrockCodecHelper.writeTag()` in CloudburstMC/Protocol
/// (via `NbtUtils.createNetworkWriter`).
///
/// If the data is empty, writes an empty network compound tag.
/// Otherwise, writes the raw bytes as-is (caller must ensure network format).
pub fn write_network_nbt_compound_raw(buf: &mut BytesMut, data: &[u8]) {
    if data.is_empty() {
        buf.extend_from_slice(&empty_network_compound());
    } else {
        buf.extend_from_slice(data);
    }
}

/// Read a complete NBT compound tag in network format from the buffer.
///
/// Network NBT uses unsigned VarInt for string lengths instead of u16 LE.
pub fn read_network_nbt_compound_raw(buf: &mut Bytes) -> Result<Vec<u8>, ProtocolError> {
    if buf.remaining() < 1 {
        return Ok(empty_network_compound());
    }

    let start_len = buf.remaining();
    let start_slice = buf.clone();

    let tag_type = buf.get_u8();

    if tag_type == 0 {
        return Ok(vec![0]);
    }

    if tag_type != 10 {
        return Ok(vec![tag_type]);
    }

    // Read name length as unsigned VarInt (network NBT format)
    let name_len = read_unsigned_varint(buf)? as usize;

    if buf.remaining() < name_len {
        return Err(ProtocolError::DeserializeError(
            "Not enough data for network NBT name".into(),
        ));
    }
    buf.advance(name_len);

    // Read compound contents (using network format for strings)
    skip_network_compound_contents(buf)?;

    let bytes_consumed = start_len - buf.remaining();
    let raw_bytes = start_slice.slice(0..bytes_consumed).to_vec();
    Ok(raw_bytes)
}

/// Returns an empty NBT compound tag in **network** format.
///
/// Format: tag type (10) + name length (0 as VarInt) + end tag (0)
#[inline]
pub fn empty_network_compound() -> Vec<u8> {
    vec![
        10, // Compound tag type
        0,  // Empty name length (VarInt = single byte 0)
        0,  // End tag
    ]
}

/// Skip compound contents in network NBT format.
fn skip_network_compound_contents(buf: &mut Bytes) -> Result<(), ProtocolError> {
    loop {
        if buf.remaining() < 1 {
            return Err(ProtocolError::DeserializeError(
                "Unexpected end of network NBT data".into(),
            ));
        }

        let tag_type = buf.get_u8();

        if tag_type == 0 {
            break;
        }

        // Skip name (VarInt length in network format)
        let name_len = read_unsigned_varint(buf)? as usize;
        if buf.remaining() < name_len {
            return Err(ProtocolError::DeserializeError(
                "Not enough data for network NBT tag name".into(),
            ));
        }
        buf.advance(name_len);

        skip_network_tag_value(buf, tag_type)?;
    }
    Ok(())
}

/// Skip a tag value in network NBT format.
fn skip_network_tag_value(buf: &mut Bytes, tag_type: u8) -> Result<(), ProtocolError> {
    match tag_type {
        0 => {}
        1 => {
            ensure_remaining(buf, 1)?;
            buf.advance(1);
        }
        2 => {
            ensure_remaining(buf, 2)?;
            buf.advance(2);
        }
        3 => {
            // Network NBT encodes Int values as VarInt.
            read_unsigned_varint(buf)?;
        }
        4 => {
            // Network NBT encodes Long values as VarLong.
            read_unsigned_varlong(buf)?;
        }
        5 => {
            ensure_remaining(buf, 4)?;
            buf.advance(4);
        }
        6 => {
            ensure_remaining(buf, 8)?;
            buf.advance(8);
        }
        7 => {
            // Byte array
            let len = read_array_length(buf)?;
            ensure_remaining(buf, len)?;
            buf.advance(len);
        }
        8 => {
            // String — VarInt length in network format
            let len = read_unsigned_varint(buf)? as usize;
            ensure_remaining(buf, len)?;
            buf.advance(len);
        }
        9 => {
            // List
            ensure_remaining(buf, 1)?;
            let list_type = buf.get_u8();
            // Java reads a list of end tags or with a negative count as an empty list
            let count = read_varint(buf)?;
            if list_type != 0 {
                for _ in 0..count {
                    skip_network_tag_value(buf, list_type)?;
                }
            }
        }
        10 => {
            skip_network_compound_contents(buf)?;
        }
        11 => {
            // Int array, the values are VarInts too
            let len = read_array_length(buf)?;
            for _ in 0..len {
                read_unsigned_varint(buf)?;
            }
        }
        12 => {
            // Long array, the values are VarLongs
            let len = read_array_length(buf)?;
            for _ in 0..len {
                read_unsigned_varlong(buf)?;
            }
        }
        _ => {
            return Err(ProtocolError::DeserializeError(format!(
                "Unknown NBT tag type: {tag_type}"
            )));
        }
    }
    Ok(())
}

/// Read a signed (zigzag) VarInt, which is how network NBT writes every int and
/// the lengths of lists and arrays. Only the lengths of strings are unsigned.
fn read_varint(buf: &mut Bytes) -> Result<i32, ProtocolError> {
    let value = read_unsigned_varint(buf)?;
    Ok((value >> 1) as i32 ^ -((value & 1) as i32))
}

fn read_array_length(buf: &mut Bytes) -> Result<usize, ProtocolError> {
    let len = read_varint(buf)?;
    usize::try_from(len).map_err(|_| {
        ProtocolError::DeserializeError(format!("Negative NBT array length: {len}"))
    })
}

/// Read an unsigned VarInt from the buffer (for network NBT string lengths).
fn read_unsigned_varint(buf: &mut Bytes) -> Result<u32, ProtocolError> {
    let mut value: u32 = 0;
    let mut shift = 0u32;
    loop {
        if buf.remaining() < 1 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let byte = buf.get_u8();
        value |= ((byte & 0x7F) as u32) << shift;
        if byte & 0x80 == 0 {
            break;
        }
        shift += 7;
        if shift >= 35 {
            return Err(ProtocolError::DeserializeError("VarInt too long".into()));
        }
    }
    Ok(value)
}

/// Read an unsigned VarLong from the buffer.
fn read_unsigned_varlong(buf: &mut Bytes) -> Result<u64, ProtocolError> {
    let mut value: u64 = 0;
    let mut shift = 0u32;
    loop {
        if buf.remaining() < 1 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let byte = buf.get_u8();
        value |= ((byte & 0x7F) as u64) << shift;
        if byte & 0x80 == 0 {
            break;
        }
        shift += 7;
        if shift >= 70 {
            return Err(ProtocolError::DeserializeError("VarLong too long".into()));
        }
    }
    Ok(value)
}

#[inline]
fn ensure_remaining(buf: &Bytes, n: usize) -> Result<(), ProtocolError> {
    if buf.remaining() < n {
        Err(ProtocolError::BufferUnderflow)
    } else {
        Ok(())
    }
}

/// Skip compound tag contents (reads until END tag).
fn skip_compound_contents(buf: &mut Bytes) -> Result<(), ProtocolError> {
    loop {
        if buf.remaining() < 1 {
            return Err(ProtocolError::DeserializeError(
                "Unexpected end of NBT data".into(),
            ));
        }

        let tag_type = buf.get_u8();

        if tag_type == 0 {
            // End tag - done with this compound
            break;
        }

        // Skip name
        if buf.remaining() < 2 {
            return Err(ProtocolError::DeserializeError(
                "Not enough data for NBT tag name length".into(),
            ));
        }
        let name_len = buf.get_u16_le() as usize;
        if buf.remaining() < name_len {
            return Err(ProtocolError::DeserializeError(
                "Not enough data for NBT tag name content".into(),
            ));
        }
        buf.advance(name_len);

        // Skip value based on type
        skip_tag_value(buf, tag_type)?;
    }

    Ok(())
}

/// Skip a tag value based on its type.
fn skip_tag_value(buf: &mut Bytes, tag_type: u8) -> Result<(), ProtocolError> {
    match tag_type {
        0 => {} // End - nothing to skip
        1 => {
            // Byte
            if buf.remaining() < 1 {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.advance(1);
        }
        2 => {
            // Short
            if buf.remaining() < 2 {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.advance(2);
        }
        3 => {
            // Int
            if buf.remaining() < 4 {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.advance(4);
        }
        4 => {
            // Long
            if buf.remaining() < 8 {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.advance(8);
        }
        5 => {
            // Float
            if buf.remaining() < 4 {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.advance(4);
        }
        6 => {
            // Double
            if buf.remaining() < 8 {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.advance(8);
        }
        7 => {
            // Byte array
            if buf.remaining() < 4 {
                return Err(ProtocolError::BufferUnderflow);
            }
            let len = buf.get_i32_le() as usize;
            if buf.remaining() < len {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.advance(len);
        }
        8 => {
            // String (Bedrock uses LE short for length)
            if buf.remaining() < 2 {
                return Err(ProtocolError::BufferUnderflow);
            }
            let len = buf.get_u16_le() as usize;
            if buf.remaining() < len {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.advance(len);
        }
        9 => {
            // List
            if buf.remaining() < 5 {
                return Err(ProtocolError::BufferUnderflow);
            }
            let list_type = buf.get_u8();
            let count = buf.get_i32_le() as usize;
            for _ in 0..count {
                skip_tag_value(buf, list_type)?;
            }
        }
        10 => {
            // Compound
            skip_compound_contents(buf)?;
        }
        11 => {
            // Int array
            if buf.remaining() < 4 {
                return Err(ProtocolError::BufferUnderflow);
            }
            let len = buf.get_i32_le() as usize;
            if buf.remaining() < len * 4 {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.advance(len * 4);
        }
        12 => {
            // Long array
            if buf.remaining() < 4 {
                return Err(ProtocolError::BufferUnderflow);
            }
            let len = buf.get_i32_le() as usize;
            if buf.remaining() < len * 8 {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.advance(len * 8);
        }
        _ => {
            return Err(ProtocolError::DeserializeError(format!(
                "Unknown NBT tag type: {tag_type}"
            )));
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_empty_compound() {
        let empty = empty_compound();
        assert_eq!(empty, vec![10, 0, 0, 0]);
    }

    #[test]
    fn test_read_empty_compound_roundtrip() {
        let original = empty_compound();
        let mut buf = Bytes::from(original.clone());
        let read = read_nbt_compound_raw(&mut buf).unwrap();
        assert_eq!(read, original);
    }

    #[test]
    fn test_read_compound_with_byte() {
        // Compound with one byte field named "x" = 42
        let nbt_data = vec![
            10, // Compound tag
            0, 0, // Empty root name
            1, // Byte tag
            1, 0,    // Name length = 1
            b'x', // Name = "x"
            42,   // Value = 42
            0,    // End tag
        ];
        let mut buf = Bytes::from(nbt_data.clone());
        let read = read_nbt_compound_raw(&mut buf).unwrap();
        assert_eq!(read, nbt_data);
        assert_eq!(buf.remaining(), 0); // All consumed
    }

    #[test]
    fn test_read_nested_compound() {
        // Compound with nested compound
        let nbt_data = vec![
            10, // Compound tag
            0, 0,  // Empty root name
            10, // Nested compound tag
            5, 0, // Name length = 5
            b'i', b'n', b'n', b'e', b'r', // Name = "inner"
            1,    // Byte tag inside nested
            1, 0,    // Name length = 1
            b'a', // Name = "a"
            1,    // Value = 1
            0,    // End nested compound
            0,    // End root compound
        ];
        let mut buf = Bytes::from(nbt_data.clone());
        let read = read_nbt_compound_raw(&mut buf).unwrap();
        assert_eq!(read, nbt_data);
    }

    #[test]
    fn test_write_empty_compound() {
        let mut buf = BytesMut::new();
        write_nbt_compound_raw(&mut buf, &[]);
        assert_eq!(buf.to_vec(), empty_compound());
    }

    #[test]
    fn test_write_raw_bytes() {
        let data = vec![10, 0, 0, 1, 1, 0, b'x', 42, 0];
        let mut buf = BytesMut::new();
        write_nbt_compound_raw(&mut buf, &data);
        assert_eq!(buf.to_vec(), data);
    }

    #[test]
    fn test_roundtrip_with_list() {
        // Compound with list of bytes
        let nbt_data = vec![
            10, // Compound tag
            0, 0, // Empty root name
            9, // List tag
            4, 0, // Name length = 4
            b'l', b'i', b's', b't', // Name = "list"
            1,    // List element type = byte
            3, 0, 0, 0, // List length = 3 (LE i32)
            1, 2, 3, // Three byte values
            0, // End compound
        ];
        let mut buf = Bytes::from(nbt_data.clone());
        let read = read_nbt_compound_raw(&mut buf).unwrap();
        assert_eq!(read, nbt_data);
    }

    #[test]
    fn test_read_network_compound_with_varint_int() {
        // Network-format NBT: string lengths and Int values are VarInts.
        let nbt_data = vec![
            10, // Compound tag
            0,  // Empty root name (VarInt length = 0)
            3,  // Int tag
            6,  // Name length = 6 (VarInt)
            b'd', b'a', b'm', b'a', b'g', b'e', // Name = "damage"
            10,   // Value = 10 (VarInt)
            0,    // End tag
        ];
        let mut buf = Bytes::from(nbt_data.clone());
        let read = read_network_nbt_compound_raw(&mut buf).unwrap();
        assert_eq!(read, nbt_data);
        assert_eq!(buf.remaining(), 0);
    }

    #[test]
    fn the_lengths_of_network_lists_and_arrays_are_signed() {
        // {a: [1b, 2b], b: [B; 5b], c: [I; -1], d: [L; 1L]}
        let tag = [
            10, 0, 9, 1, b'a', 1, 4, 1, 2, 7, 1, b'b', 2, 5, 11, 1, b'c', 2, 1, 12, 1, b'd', 2, 2,
            0,
        ];
        let mut buf = Bytes::from([&tag[..], &[77]].concat());
        assert_eq!(read_network_nbt_compound_raw(&mut buf).unwrap(), tag);
        assert_eq!(buf.remaining(), 1);

        let mut negative = Bytes::from_static(&[10, 0, 11, 0, 1, 0]);
        assert!(read_network_nbt_compound_raw(&mut negative).is_err());
    }
}
