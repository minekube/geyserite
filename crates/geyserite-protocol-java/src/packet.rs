//! Packet types and traits for the Java protocol
//!
//! Ported from: org/geysermc/mcprotocollib/network/packet/Packet.java
//! Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/network/packet/Packet.java

use bytes::{Buf, BufMut, Bytes, BytesMut};
use uuid::Uuid;

use crate::crypt::ConnectionSettings;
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
    /// What the connection uses once this packet was sent
    settings_after: Option<ConnectionSettings>,
}

impl RawPacket {
    /// Create a new raw packet
    pub fn new(id: i32, data: Bytes) -> Self {
        Self {
            id,
            data,
            diagnostic_kind: OutboundDiagnosticKind::None,
            settings_after: None,
        }
    }

    /// Everything after this packet is sent with the settings
    pub fn with_settings_after(mut self, settings: ConnectionSettings) -> Self {
        self.settings_after = Some(settings);
        self
    }

    pub fn settings_after(&self) -> Option<&ConnectionSettings> {
        self.settings_after.as_ref()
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
    use super::{read_key, write_string, OutboundDiagnosticKind, RawPacket};
    use crate::data::ResourceKey;
    use bytes::{Bytes, BytesMut};

    #[test]
    fn names_belong_to_minecraft_if_they_do_not_say_whose_they_are() {
        for (name, whole) in [
            ("foo", "minecraft:foo"),
            (":foo", "minecraft:foo"),
            ("minecraft:foo", "minecraft:foo"),
            ("own:a/b", "own:a/b"),
        ] {
            let mut buf = BytesMut::new();
            write_string(&mut buf, name);
            assert_eq!(read_key(&mut buf.freeze()).unwrap(), whole);
            assert_eq!(ResourceKey::parse(name).to_string(), whole);
        }
    }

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

/// What Java allows a string to have when a packet sets no other limit
const MAX_STRING_LENGTH: usize = i16::MAX as usize;

fn decoding(message: impl Into<String>) -> JavaProtocolError {
    JavaProtocolError::Decoding(message.into())
}

/// Read a string from a buffer (VarInt length prefix + UTF-8 bytes)
pub fn read_string(buf: &mut impl Buf) -> Result<String> {
    read_string_max(buf, MAX_STRING_LENGTH)
}

/// Reads a name like `minecraft:stone`. It is one of Minecraft's if it doesn't say whose it is.
/// Java also refuses names with other characters than its own ones, which are taken here.
///
/// Ported from: `MinecraftTypes.readResourceLocation`
pub fn read_key(buf: &mut impl Buf) -> Result<String> {
    let key = read_string(buf)?;
    Ok(match key.find(':') {
        Some(0) => format!("minecraft{key}"),
        Some(_) => key,
        None => format!("minecraft:{key}"),
    })
}

/// Read a string with at most `max` UTF-16 units, which is how Java counts
pub fn read_string_max(buf: &mut impl Buf, max: usize) -> Result<String> {
    let length = read_length(buf)?;
    if length > max * 3 {
        return Err(decoding(format!("String of {length} bytes, but the limit is {max} characters")));
    }
    let string = String::from_utf8(read_bytes(buf, length)?)
        .map_err(|e| decoding(format!("Invalid UTF-8: {e}")))?;
    if string.encode_utf16().count() > max {
        return Err(decoding(format!("String is longer than {max} characters")));
    }
    Ok(string)
}

/// Read a length that must not be negative
pub(crate) fn read_length(buf: &mut impl Buf) -> Result<usize> {
    let length = read_varint(buf)?;
    usize::try_from(length).map_err(|_| decoding(format!("Negative length {length}")))
}

/// Read the length of a list, whose elements have at least one byte each
pub(crate) fn read_count(buf: &mut impl Buf) -> Result<usize> {
    let count = read_length(buf)?;
    if buf.remaining() < count {
        return Err(decoding(format!("List of {count}, but only {} bytes are left", buf.remaining())));
    }
    Ok(count)
}

/// Read exactly `length` bytes
pub(crate) fn read_bytes(buf: &mut impl Buf, length: usize) -> Result<Vec<u8>> {
    if buf.remaining() < length {
        return Err(decoding(format!("Expected {length} bytes, but only {} are left", buf.remaining())));
    }
    let mut bytes = vec![0; length];
    buf.copy_to_slice(&mut bytes);
    Ok(bytes)
}

/// Read a byte array with its length in front
pub(crate) fn read_byte_array(buf: &mut impl Buf) -> Result<Vec<u8>> {
    read_byte_array_max(buf, usize::MAX)
}

/// Read a byte array that Java limits to `max` bytes
pub(crate) fn read_byte_array_max(buf: &mut impl Buf, max: usize) -> Result<Vec<u8>> {
    let length = read_length(buf)?;
    if length > max {
        return Err(decoding(format!("Byte array of {length}, but the limit is {max}")));
    }
    read_bytes(buf, length)
}

pub(crate) fn write_byte_array(buf: &mut impl BufMut, bytes: &[u8]) {
    write_varint(buf, bytes.len() as i32);
    buf.put_slice(bytes);
}

pub(crate) fn read_bool(buf: &mut impl Buf) -> Result<bool> {
    Ok(buf.try_get_u8()? != 0)
}

pub(crate) fn write_bool(buf: &mut impl BufMut, value: bool) {
    buf.put_u8(u8::from(value));
}

pub(crate) fn read_uuid(buf: &mut impl Buf) -> Result<Uuid> {
    Ok(Uuid::from_u128(buf.try_get_u128()?))
}

pub(crate) fn write_uuid(buf: &mut impl BufMut, uuid: Uuid) {
    buf.put_u128(uuid.as_u128());
}

/// Read a value that has a boolean in front, which tells whether it exists
pub(crate) fn read_nullable<B: Buf, T>(
    buf: &mut B,
    read: impl FnOnce(&mut B) -> Result<T>,
) -> Result<Option<T>> {
    read_bool(buf)?.then(|| read(buf)).transpose()
}

pub(crate) fn write_nullable<B: BufMut, T>(
    buf: &mut B,
    value: Option<T>,
    write: impl FnOnce(&mut B, T),
) {
    write_bool(buf, value.is_some());
    if let Some(value) = value {
        write(buf, value);
    }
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
    // A wrong length can't reserve much memory
    let mut list = Vec::with_capacity(length.min(buf.remaining()).min(1024));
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

/// Read everything that is left of the packet
pub(crate) fn rest(buf: &mut impl Buf) -> Vec<u8> {
    buf.copy_to_bytes(buf.remaining()).to_vec()
}

/// The value at the position `id`, like `VALUES[id]` of an enum in Java
pub(crate) fn by_ordinal<T: Copy>(id: i32, values: &[T]) -> Option<T> {
    values.get(usize::try_from(id).ok()?).copied()
}

/// An enum whose values have their position as id, like the enums of Java
macro_rules! numbered {
    ($(#[$attribute:meta])* enum $name:ident: $int:ident { $($(#[$doc:meta])* $value:ident),* $(,)? }) => {
        $(#[$attribute])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        #[repr($int)]
        pub enum $name {
            $($(#[$doc])* $value),*
        }

        impl $name {
            /// All values, ordered by their id
            pub const VALUES: &'static [Self] = &[$(Self::$value),*];

            pub fn from_id(id: $int) -> Option<Self> {
                Self::VALUES.get(usize::try_from(id).ok()?).copied()
            }
        }
    };
}
pub(crate) use numbered;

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
