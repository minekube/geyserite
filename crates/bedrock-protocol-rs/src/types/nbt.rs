//! Reads NBT without parsing it: the bytes of a tag, checked, are the value
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/codec/BaseBedrockCodecHelper.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/codec/BaseBedrockCodecHelper.java
//!
//! The rules are those of `NBTInputStream` with a `NetworkDataInputStream` or a
//! `LittleEndianDataInputStream` of org.cloudburstmc.nbt.

use crate::types::{ProtocolError, ProtocolResult, VarIntRead};
use crate::wire::limits;
use bytes::{Buf, Bytes, BytesMut};

const MAX_DEPTH: usize = 16;

/// How ints, longs and the lengths of strings are written.
#[derive(Clone, Copy, PartialEq)]
enum Format {
    LittleEndian,
    Network,
}

/// `readTag`
pub fn read_network_nbt_compound_raw(buf: &mut Bytes) -> ProtocolResult<Vec<u8>> {
    raw(buf, limits::NETWORK_NBT, |buf| compound(buf, Format::Network))
}

/// `NbtUtils.createReaderLE(buffer, max).readTag()`
pub fn read_nbt_compound_raw(buf: &mut Bytes, max: usize) -> ProtocolResult<Vec<u8>> {
    raw(buf, max, |buf| compound(buf, Format::LittleEndian))
}

/// `readTag` for a tag of any type
pub fn read_network_nbt_raw(buf: &mut Bytes) -> ProtocolResult<Vec<u8>> {
    raw(buf, limits::NETWORK_NBT, |buf| match buf.read_u8()? {
        0 => Ok(()),
        tag_type => {
            skip(buf, 8, Format::Network, MAX_DEPTH)?;
            skip(buf, tag_type, Format::Network, MAX_DEPTH)
        }
    })
}

/// `readTagValue(buffer, NbtType.COMPOUND)`: without the type and the name in front
pub fn read_network_nbt_value_raw(buf: &mut Bytes) -> ProtocolResult<Vec<u8>> {
    raw(buf, limits::NETWORK_NBT, |buf| skip(buf, 10, Format::Network, MAX_DEPTH))
}

/// `writeTag`. No bytes at all mean an empty compound.
pub fn write_network_nbt_compound_raw(buf: &mut BytesMut, data: &[u8]) {
    if data.is_empty() {
        buf.extend_from_slice(&empty_network_compound());
    } else {
        buf.extend_from_slice(data);
    }
}

pub fn empty_network_compound() -> Vec<u8> {
    vec![10, 0, 0]
}

fn raw(buf: &mut Bytes, max: usize, read: impl FnOnce(&mut Bytes) -> ProtocolResult<()>) -> ProtocolResult<Vec<u8>> {
    let start = buf.slice(..buf.len().min(max));
    let mut rest = start.clone();
    read(&mut rest)?;
    let len = start.len() - rest.len();
    buf.advance(len);
    Ok(start[..len].to_vec())
}

fn compound(buf: &mut Bytes, format: Format) -> ProtocolResult<()> {
    let tag_type = buf.read_u8()?;
    if tag_type != 10 {
        return Err(ProtocolError::DeserializeError(format!(
            "Expected a compound but received the NBT type {tag_type}"
        )));
    }
    skip(buf, 8, format, MAX_DEPTH)?;
    skip(buf, 10, format, MAX_DEPTH)
}

fn skip(buf: &mut Bytes, tag_type: u8, format: Format, depth: usize) -> ProtocolResult<()> {
    match tag_type {
        0 => Ok(()),
        1 => advance(buf, 1),
        2 => advance(buf, 2),
        3 => int(buf, format).map(drop),
        4 if format == Format::Network => buf.read_var_long().map(drop),
        5 => advance(buf, 4),
        4 | 6 => advance(buf, 8),
        7 => {
            let len = array_len(buf, format)?;
            advance(buf, len)
        }
        8 => {
            let len = match format {
                Format::Network => buf.read_unsigned_var_int()? as usize,
                Format::LittleEndian => buf.read_u16_le()? as usize,
            };
            advance(buf, len)
        }
        9 => {
            let entry = buf.read_u8()?;
            let len = int(buf, format)?;
            if entry == 0 {
                return Ok(());
            }
            let depth = deeper(depth)?;
            (0..len).try_for_each(|_| skip(buf, entry, format, depth))
        }
        10 => {
            let depth = deeper(depth)?;
            loop {
                match buf.read_u8()? {
                    0 => return Ok(()),
                    entry => {
                        skip(buf, 8, format, depth)?;
                        skip(buf, entry, format, depth)?;
                    }
                }
            }
        }
        11 => {
            let len = array_len(buf, format)?;
            (0..len).try_for_each(|_| int(buf, format).map(drop))
        }
        12 => {
            let len = array_len(buf, format)?;
            (0..len).try_for_each(|_| skip(buf, 4, format, depth))
        }
        _ => Err(ProtocolError::DeserializeError(format!("Unknown NBT type {tag_type}"))),
    }
}

fn int(buf: &mut Bytes, format: Format) -> ProtocolResult<i32> {
    match format {
        Format::Network => buf.read_var_int(),
        Format::LittleEndian => buf.read_i32_le(),
    }
}

fn array_len(buf: &mut Bytes, format: Format) -> ProtocolResult<usize> {
    let len = int(buf, format)?;
    usize::try_from(len).map_err(|_| ProtocolError::DeserializeError(format!("Negative array length: {len}")))
}

fn deeper(depth: usize) -> ProtocolResult<usize> {
    depth.checked_sub(1).ok_or_else(|| ProtocolError::DeserializeError("NBT compound is too deeply nested".into()))
}

fn advance(buf: &mut Bytes, len: usize) -> ProtocolResult<()> {
    if buf.remaining() < len {
        return Err(ProtocolError::BufferUnderflow);
    }
    buf.advance(len);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(bytes: &[u8]) -> ProtocolResult<(Vec<u8>, usize)> {
        let mut buf = Bytes::copy_from_slice(bytes);
        read_network_nbt_compound_raw(&mut buf).map(|raw| (raw, buf.len()))
    }

    /// {a: [1b, 2b], b: 300, c: [I; -1]} the way NBTOutputStream writes it
    const COMPOUND: [u8; 25] =
        [10, 0, 9, 1, b'a', 1, 4, 1, 2, 3, 1, b'b', 0xD8, 0x04, 11, 1, b'c', 2, 1, 8, 1, b'd', 1, b'x', 0];

    #[test]
    fn the_lengths_of_lists_are_signed_varints() {
        let mut bytes = COMPOUND.to_vec();
        bytes.push(77);
        assert_eq!(read(&bytes).unwrap(), (COMPOUND.to_vec(), 1));
    }

    #[test]
    fn every_cut_is_an_error() {
        for len in 0..COMPOUND.len() {
            assert!(read(&COMPOUND[..len]).is_err(), "{len}");
        }
    }

    #[test]
    fn only_a_compound_is_accepted() {
        assert!(read(&[0]).is_err());
        assert!(read(&[1, 0, 5]).is_err());
    }

    #[test]
    fn the_depth_is_limited() {
        let nested = |depth: usize| {
            let mut bytes = vec![10, 0];
            bytes.extend([10, 0].repeat(depth));
            bytes.extend(vec![0; depth + 1]);
            bytes
        };
        assert!(read(&nested(15)).is_ok());
        assert!(read(&nested(17)).is_err());
        assert!(read(&nested(100_000)).is_err());
    }

    #[test]
    fn a_huge_length_reads_nothing() {
        // [I; 2147483647 entries]
        assert!(read(&[10, 0, 11, 0, 0xFE, 0xFF, 0xFF, 0xFF, 0x0F, 1]).is_err());
        assert!(read(&[10, 0, 7, 0, 0xFF, 0xFF, 0xFF, 0xFF, 0x0F, 1]).is_err());
    }

    #[test]
    fn the_size_is_limited() {
        let mut bytes = vec![10, 0, 0, 7, 0, 0];
        bytes.extend(100i32.to_le_bytes());
        bytes.extend([0; 101]);
        assert!(read_nbt_compound_raw(&mut Bytes::from(bytes.clone()), 1000).is_ok());
        assert!(read_nbt_compound_raw(&mut Bytes::from(bytes), 50).is_err());
    }
}
