//! Packet types and traits for the Java protocol
//!
//! Ported from: org/geysermc/mcprotocollib/network/packet/Packet.java
//! Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/network/packet/Packet.java

use bytes::{Buf, BufMut, Bytes, BytesMut};

use crate::error::{JavaProtocolError, Result};
use crate::state::ProtocolState;

/// Trait for Java protocol packets
///
/// Based on MCProtocolLib's Packet interface.
pub trait Packet: Send + Sync {
    /// Get the packet ID for this packet type
    fn packet_id(&self) -> i32;

    /// Get the protocol state this packet belongs to
    fn state(&self) -> ProtocolState;

    /// Encode the packet to bytes
    fn encode(&self, buf: &mut BytesMut) -> Result<()>;

    /// Decode the packet from bytes
    fn decode(buf: &mut Bytes) -> Result<Self>
    where
        Self: Sized;
}

/// Direction of packet flow
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PacketDirection {
    /// Packet sent from client to server (serverbound)
    Serverbound,
    /// Packet sent from server to client (clientbound)
    Clientbound,
}

/// A fixed, local-only diagnostic tag carried through the outbound sender queue.
///
/// This tag is intentionally data-free and is not a protocol field. `PacketCodec` serializes
/// only [`RawPacket::id`] and [`RawPacket::data`], so the tag cannot alter Java wire framing.
#[derive(Debug, Clone, Copy, Default, Eq, PartialEq)]
pub enum OutboundDiagnosticKind {
    #[default]
    None,
    JavaChatCommand,
}

/// Raw packet data before/after encoding
#[derive(Debug, Clone)]
pub struct RawPacket {
    /// Packet ID
    pub id: i32,
    /// Raw packet data (after ID)
    pub data: Bytes,
    diagnostic_kind: OutboundDiagnosticKind,
}

impl RawPacket {
    /// Create a new raw packet
    pub fn new(id: i32, data: Bytes) -> Self {
        Self {
            id,
            data,
            diagnostic_kind: OutboundDiagnosticKind::None,
        }
    }

    /// Mark this packet as the fixed Java-chat-command milestone for the explicit, test-only
    /// lifecycle artifact. This is local queue metadata, never serialized protocol data.
    pub fn with_java_chat_command_diagnostic(mut self) -> Self {
        self.diagnostic_kind = OutboundDiagnosticKind::JavaChatCommand;
        self
    }

    /// Return local-only outbound diagnostic metadata.
    pub fn diagnostic_kind(&self) -> OutboundDiagnosticKind {
        self.diagnostic_kind
    }

    /// Get the total size of this packet (ID varint + data)
    pub fn size(&self) -> usize {
        varint_size(self.id) + self.data.len()
    }
}

#[cfg(test)]
mod tests {
    use super::{OutboundDiagnosticKind, RawPacket};
    use bytes::Bytes;

    #[test]
    fn diagnostic_tag_is_explicit_and_defaults_to_none() {
        let untagged = RawPacket::new(7, Bytes::new());
        assert_eq!(untagged.diagnostic_kind(), OutboundDiagnosticKind::None);

        let tagged = RawPacket::new(7, Bytes::new()).with_java_chat_command_diagnostic();
        assert_eq!(
            tagged.diagnostic_kind(),
            OutboundDiagnosticKind::JavaChatCommand
        );
    }
}

/// Calculate the size of a VarInt when encoded
pub fn varint_size(value: i32) -> usize {
    let value = value as u32;
    match value {
        0..=0x7F => 1,
        0x80..=0x3FFF => 2,
        0x4000..=0x1FFFFF => 3,
        0x200000..=0xFFFFFFF => 4,
        _ => 5,
    }
}

/// Read a VarInt from a buffer
pub fn read_varint(buf: &mut impl Buf) -> Result<i32> {
    let mut result = 0i32;
    let mut shift = 0;

    loop {
        if !buf.has_remaining() {
            return Err(crate::error::JavaProtocolError::Decoding(
                "Incomplete VarInt".to_string(),
            ));
        }

        let byte = buf.get_u8();
        result |= ((byte & 0x7F) as i32) << shift;

        if byte & 0x80 == 0 {
            break;
        }

        shift += 7;
        if shift >= 32 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "VarInt too large".to_string(),
            ));
        }
    }

    Ok(result)
}

/// Write a VarInt to a buffer
pub fn write_varint(buf: &mut impl BufMut, value: i32) {
    let mut value = value as u32;
    loop {
        if value & !0x7F == 0 {
            buf.put_u8(value as u8);
            return;
        }
        buf.put_u8((value & 0x7F | 0x80) as u8);
        value >>= 7;
    }
}

fn decoding(message: impl Into<String>) -> JavaProtocolError {
    JavaProtocolError::Decoding(message.into())
}

/// Read a string from a buffer (VarInt length prefix + UTF-8 bytes)
pub fn read_string(buf: &mut impl Buf) -> Result<String> {
    let len = read_varint(buf)? as usize;
    if buf.remaining() < len {
        return Err(crate::error::JavaProtocolError::Decoding(
            "Incomplete string".to_string(),
        ));
    }
    let bytes = buf.copy_to_bytes(len);
    String::from_utf8(bytes.to_vec()).map_err(|e| {
        crate::error::JavaProtocolError::Decoding(format!("Invalid UTF-8: {e}"))
    })
}

/// Read a length that must not be negative
pub(crate) fn read_length(buf: &mut impl Buf) -> Result<usize> {
    let length = read_varint(buf)?;
    usize::try_from(length).map_err(|_| decoding(format!("Negative length {length}")))
}

/// Read a list with its length in front
pub(crate) fn read_list<B: Buf, T>(
    buf: &mut B,
    read: impl FnMut(&mut B) -> Result<T>,
) -> Result<Vec<T>> {
    read_list_max(buf, usize::MAX, read)
}

/// Read a list that Java limits to `max` elements
pub(crate) fn read_list_max<B: Buf, T>(
    buf: &mut B,
    max: usize,
    mut read: impl FnMut(&mut B) -> Result<T>,
) -> Result<Vec<T>> {
    let length = read_length(buf)?;
    if length > max {
        return Err(decoding(format!("List of {length}, but the limit is {max}")));
    }
    // Every element has at least one byte, so a wrong length can't reserve much memory
    let mut list = Vec::with_capacity(length.min(buf.remaining()));
    for _ in 0..length {
        list.push(read(buf)?);
    }
    Ok(list)
}

pub(crate) fn write_list<B: BufMut, T>(buf: &mut B, list: &[T], mut write: impl FnMut(&mut B, &T)) {
    write_varint(buf, list.len() as i32);
    for value in list {
        write(buf, value);
    }
}

/// Read a VarInt that is the id of a value
pub(crate) fn read_enum<T>(
    buf: &mut impl Buf,
    name: &str,
    from_id: impl FnOnce(i32) -> Option<T>,
) -> Result<T> {
    let id = read_varint(buf)?;
    known(id, name, from_id)
}

/// The value of an id that was read, which fails if there is none
pub(crate) fn known<I: Copy + std::fmt::Display, T>(
    id: I,
    name: &str,
    from_id: impl FnOnce(I) -> Option<T>,
) -> Result<T> {
    from_id(id).ok_or_else(|| decoding(format!("Unknown {name} {id}")))
}

/// Write a string to a buffer
pub fn write_string(buf: &mut impl BufMut, value: &str) {
    let bytes = value.as_bytes();
    let length = i32::try_from(bytes.len()).expect("Java protocol string length exceeds i32");
    write_varint(buf, length);
    buf.put_slice(bytes);
}

/// Read a VarLong from a buffer
pub fn read_varlong(buf: &mut impl Buf) -> Result<i64> {
    let mut result = 0i64;
    let mut shift = 0;

    loop {
        if !buf.has_remaining() {
            return Err(crate::error::JavaProtocolError::Decoding(
                "Incomplete VarLong".to_string(),
            ));
        }

        let byte = buf.get_u8();
        result |= ((byte & 0x7F) as i64) << shift;

        if byte & 0x80 == 0 {
            break;
        }

        shift += 7;
        if shift >= 64 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "VarLong too large".to_string(),
            ));
        }
    }

    Ok(result)
}

/// Write a VarLong to a buffer
pub fn write_varlong(buf: &mut impl BufMut, value: i64) {
    let mut value = value as u64;
    loop {
        if value & !0x7F == 0 {
            buf.put_u8(value as u8);
            return;
        }
        buf.put_u8((value & 0x7F | 0x80) as u8);
        value >>= 7;
    }
}
