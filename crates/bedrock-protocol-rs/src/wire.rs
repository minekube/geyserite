//! How the fields of a packet are written
//!
//! `#[derive(BedrockPacket)]` and `#[derive(Wire)]` write a field the way its type says
//! ([`Wire`]), or the way the field asks for with `#[wire(...)]` ([`Codec`]). Reading never
//! panics, and never allocates more than the bytes that are really there can fill.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/codec/BaseBedrockCodecHelper.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/codec/BaseBedrockCodecHelper.java

#![expect(trivial_numeric_casts, reason = "the macros are for all numbers, also for the biggest")]

use bytes::{Buf, BufMut, Bytes, BytesMut};
use std::marker::PhantomData;

use crate::packet::VersionedPacket;
use crate::types::nbt::{read_network_nbt_compound_raw, read_network_nbt_raw, write_network_nbt_compound_raw};
use crate::types::{ProtocolError, ProtocolResult, VarIntRead, VarIntWrite, Vector2f, Vector3f, Vector3i};

pub use crate::types::item::{ItemInstance, NetworkItemStack, StackSince};

/// `EncodingSettings.DEFAULT`: the limits for what a client sends.
pub mod limits {
    pub const LIST: usize = 1536;
    pub const BYTE_ARRAY: usize = 1024 * 1024;
    pub const NETWORK_NBT: usize = 1024 * 1536;
    pub const ITEM_NBT: usize = 1024 * 100;
    pub const STRING: usize = 1024 * 32;
    pub const GEOMETRY_DATA: usize = 1024 * 512;
    pub const ITEM_STACK_TAG: usize = 64;
    pub const INVENTORY_ACTIONS_OR_REQUESTS: usize = 100;
    pub const CRAFT_RESULTS: usize = 16;
    /// `EncodingSettings.CLIENT`, for the long lists that only a server sends
    pub const CLIENTBOUND_LIST: usize = 10240;
}

/// A type with one obvious way to be written.
pub trait Wire: Sized {
    fn write(&self, buf: &mut BytesMut, version: i32) -> ProtocolResult<()>;
    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<Self>;
}

/// A way to write `T`, for the fields that name it with `#[wire(...)]`.
pub trait Codec<T> {
    fn write(value: &T, buf: &mut BytesMut, version: i32) -> ProtocolResult<()>;
    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<T>;
}

/// Numbers and enums: everything that every number codec can carry.
pub trait WireInt: Copy {
    fn to_wire(self) -> i64;
    fn from_wire(value: i64) -> ProtocolResult<Self>;
}

macro_rules! wire_int {
    ($($ty:ty)*) => {$(
        impl WireInt for $ty {
            fn to_wire(self) -> i64 { self as i64 }
            fn from_wire(value: i64) -> ProtocolResult<Self> { Ok(value as $ty) }
        }
    )*};
}
wire_int!(u8 i8 u16 i16 u32 i32 u64 i64);

/// An enum whose ids stand next to its names. The first one is the default.
macro_rules! wire_enum {
    ($(#[$meta:meta])* pub enum $name:ident { $first:ident = $first_id:literal, $($(#[$vmeta:meta])* $variant:ident = $id:literal,)* }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
        pub enum $name { #[default] $first = $first_id, $($(#[$vmeta])* $variant = $id,)* }

        impl $name {
            pub const ALL: &[Self] = &[Self::$first, $(Self::$variant),*];

            pub fn from_id(id: i64) -> Option<Self> {
                match id {
                    $first_id => Some(Self::$first),
                    $($id => Some(Self::$variant),)*
                    _ => None,
                }
            }
        }

        impl $crate::wire::WireInt for $name {
            fn to_wire(self) -> i64 { self as i64 }
            fn from_wire(value: i64) -> $crate::types::ProtocolResult<Self> {
                Self::from_id(value).ok_or($crate::types::ProtocolError::InvalidEnumValue(value as i32))
            }
        }
    };
}
pub(crate) use wire_enum;

/// An enum whose ids are the positions of its names. [`Name`] writes it as its name.
pub trait Named: WireInt {
    const NAMES: &'static [&'static str];
}

pub struct Name;
impl<T: Named> Codec<T> for Name {
    fn write(value: &T, buf: &mut BytesMut, _: i32) -> ProtocolResult<()> {
        buf.write_string(T::NAMES[value.to_wire() as usize]);
        Ok(())
    }
    fn read(buf: &mut Bytes, _: i32) -> ProtocolResult<T> {
        let name = buf.read_string()?;
        let id = T::NAMES.iter().position(|known| *known == name);
        T::from_wire(id.ok_or_else(|| ProtocolError::DeserializeError(format!("unknown name {name}")))? as i64)
    }
}

/// Lets the number codecs carry an enum that already has `TryFrom` for its ids.
macro_rules! wire_id {
    ($($name:ident: $repr:ty),*) => {$(
        impl $crate::wire::WireInt for $name {
            fn to_wire(self) -> i64 { self as i64 }
            fn from_wire(value: i64) -> $crate::types::ProtocolResult<Self> { Self::try_from(value as $repr) }
        }
    )*};
}
pub(crate) use wire_id;

/// Fails instead of panicking when fewer than `size` bytes are left.
pub fn need(buf: &Bytes, size: usize) -> ProtocolResult<()> {
    if buf.remaining() < size {
        Err(ProtocolError::BufferUnderflow)
    } else {
        Ok(())
    }
}

/// The length of a list, `max` at most. `readArray(buffer, array, function, maxLength)`.
pub fn read_len(buf: &mut Bytes, max: usize) -> ProtocolResult<usize> {
    check_len(buf.read_unsigned_var_int()? as usize, max)
}

pub fn check_len(len: usize, max: usize) -> ProtocolResult<usize> {
    if len > max {
        return Err(ProtocolError::DeserializeError(format!("{len} entries, but the maximum is {max}")));
    }
    Ok(len)
}

/// Reads `len` entries. Only the bytes that are there decide how much memory is reserved.
pub fn read_entries<T>(
    buf: &mut Bytes,
    len: usize,
    mut read: impl FnMut(&mut Bytes) -> ProtocolResult<T>,
) -> ProtocolResult<Vec<T>> {
    let mut list = Vec::with_capacity(len.min(buf.remaining()).min(4096));
    for _ in 0..len {
        list.push(read(buf)?);
    }
    Ok(list)
}

/// A list with the length in front. `readArray(buffer, array, function)`.
pub fn read_list<T>(buf: &mut Bytes, read: impl FnMut(&mut Bytes) -> ProtocolResult<T>) -> ProtocolResult<Vec<T>> {
    let len = read_len(buf, limits::LIST)?;
    read_entries(buf, len, read)
}

pub fn write_list<T>(
    buf: &mut BytesMut,
    list: &[T],
    mut write: impl FnMut(&mut BytesMut, &T) -> ProtocolResult<()>,
) -> ProtocolResult<()> {
    buf.write_unsigned_var_int(list.len() as u32);
    list.iter().try_for_each(|entry| write(buf, entry))
}

/// One big VarInt with a bit for each flag. `writeLargeVarIntFlags`.
pub fn write_big_flags(buf: &mut BytesMut, flags: impl IntoIterator<Item = u32>) {
    let mut groups = vec![0u8];
    for flag in flags {
        let group = flag as usize / 7;
        groups.resize(groups.len().max(group + 1), 0);
        groups[group] |= 1 << (flag % 7);
    }
    let last = groups.len() - 1;
    groups[..last].iter_mut().for_each(|group| *group |= 0x80);
    buf.put_slice(&groups);
}

/// The flags below `count` that are set. Java ignores the few bits above in the last byte too.
pub fn read_big_flags(buf: &mut Bytes, count: u32) -> ProtocolResult<Vec<u32>> {
    let mut flags = Vec::new();
    for shift in (0..count).step_by(7) {
        let byte = buf.read_u8()?;
        flags.extend((0..7).filter(|bit| byte >> bit & 1 == 1).map(|bit| shift + bit).filter(|flag| *flag < count));
        if byte & 0x80 == 0 {
            return Ok(flags);
        }
    }
    Err(ProtocolError::VarIntTooLarge)
}

/// `readOptional`: a boolean, then the value if there is one.
pub fn read_optional<T>(
    buf: &mut Bytes,
    read: impl FnOnce(&mut Bytes) -> ProtocolResult<T>,
) -> ProtocolResult<Option<T>> {
    if buf.read_bool()? {
        read(buf).map(Some)
    } else {
        Ok(None)
    }
}

pub fn write_optional<T>(
    buf: &mut BytesMut,
    value: Option<&T>,
    write: impl FnOnce(&mut BytesMut, &T) -> ProtocolResult<()>,
) -> ProtocolResult<()> {
    buf.write_bool(value.is_some());
    value.map_or(Ok(()), |value| write(buf, value))
}

macro_rules! fixed {
    ($($codec:ident $repr:ty, $put:ident, $get:ident;)*) => {$(
        pub struct $codec;
        impl<T: WireInt> Codec<T> for $codec {
            fn write(value: &T, buf: &mut BytesMut, _: i32) -> ProtocolResult<()> {
                buf.$put(value.to_wire() as $repr);
                Ok(())
            }
            fn read(buf: &mut Bytes, _: i32) -> ProtocolResult<T> {
                need(buf, std::mem::size_of::<$repr>())?;
                T::from_wire(buf.$get() as i64)
            }
        }
    )*};
}
fixed! {
    U8 u8, put_u8, get_u8;
    I8 i8, put_i8, get_i8;
    U16Le u16, put_u16_le, get_u16_le;
    I16Le i16, put_i16_le, get_i16_le;
    U32Le u32, put_u32_le, get_u32_le;
    I32Le i32, put_i32_le, get_i32_le;
    I32Be i32, put_i32, get_i32;
    I64Le i64, put_i64_le, get_i64_le;
}

macro_rules! var {
    ($($(#[$meta:meta])* $codec:ident $repr:ty, $write:ident, $read:ident;)*) => {$(
        $(#[$meta])*
        pub struct $codec;
        impl<T: WireInt> Codec<T> for $codec {
            fn write(value: &T, buf: &mut BytesMut, _: i32) -> ProtocolResult<()> {
                buf.$write(value.to_wire() as $repr);
                Ok(())
            }
            fn read(buf: &mut Bytes, _: i32) -> ProtocolResult<T> {
                T::from_wire(buf.$read()? as i64)
            }
        }
    )*};
}
var! {
    /// `VarInts.writeInt`
    VarInt i32, write_var_int, read_var_int;
    /// `VarInts.writeUnsignedInt`
    VarUint u32, write_unsigned_var_int, read_unsigned_var_int;
    /// `VarInts.writeLong`
    VarLong i64, write_var_long, read_var_long;
    /// `VarInts.writeUnsignedLong`
    VarUlong u64, write_unsigned_var_long, read_unsigned_var_long;
}

macro_rules! wire_as {
    ($($ty:ty = $codec:ty;)*) => {$(
        impl Wire for $ty {
            fn write(&self, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> { <$codec as Codec<Self>>::write(self, buf, version) }
            fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<Self> { <$codec as Codec<Self>>::read(buf, version) }
        }
    )*};
}
wire_as! {
    u8 = U8; i8 = I8; u16 = U16Le; i16 = I16Le; u32 = U32Le; i32 = VarInt; u64 = I64Le; i64 = I64Le;
}

macro_rules! wire_with {
    ($($ty:ty: $write:expr, $read:expr;)*) => {$(
        impl Wire for $ty {
            fn write(&self, buf: &mut BytesMut, _: i32) -> ProtocolResult<()> {
                let write: fn(&Self, &mut BytesMut) = $write;
                write(self, buf);
                Ok(())
            }
            fn read(buf: &mut Bytes, _: i32) -> ProtocolResult<Self> {
                let read: fn(&mut Bytes) -> ProtocolResult<Self> = $read;
                read(buf)
            }
        }
    )*};
}
wire_with! {
    f32: |v, b| b.put_f32_le(*v), |b| b.read_float_le();
    f64: |v, b| b.put_f64_le(*v), |b| { need(b, 8)?; Ok(b.get_f64_le()) };
    bool: |v, b| b.write_bool(*v), |b| b.read_bool();
    String: |v, b| b.write_string(v), |b| b.read_string();
    uuid::Uuid: |v, b| b.write_uuid(v), |b| b.read_uuid();
    Vector2f: |v, b| v.serialize(b), Vector2f::deserialize;
    Vector3f: |v, b| v.serialize(b), Vector3f::deserialize;
    Vector3i: |v, b| v.serialize_var(b), Vector3i::deserialize_var;
}

impl Wire for (f32, f32) {
    fn write(&self, buf: &mut BytesMut, _: i32) -> ProtocolResult<()> {
        buf.put_f32_le(self.0);
        buf.put_f32_le(self.1);
        Ok(())
    }
    fn read(buf: &mut Bytes, _: i32) -> ProtocolResult<Self> {
        Ok((buf.read_float_le()?, buf.read_float_le()?))
    }
}

impl Wire for (f32, f32, f32) {
    fn write(&self, buf: &mut BytesMut, _: i32) -> ProtocolResult<()> {
        buf.put_f32_le(self.0);
        buf.put_f32_le(self.1);
        buf.put_f32_le(self.2);
        Ok(())
    }
    fn read(buf: &mut Bytes, _: i32) -> ProtocolResult<Self> {
        Ok((buf.read_float_le()?, buf.read_float_le()?, buf.read_float_le()?))
    }
}

impl<T: Wire> Wire for Vec<T> {
    fn write(&self, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        write_list(buf, self, |buf, entry| entry.write(buf, version))
    }
    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<Self> {
        read_list(buf, |buf| T::read(buf, version))
    }
}

impl<T: Wire> Wire for Option<T> {
    fn write(&self, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        write_optional(buf, self.as_ref(), |buf, value| value.write(buf, version))
    }
    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<Self> {
        read_optional(buf, |buf| T::read(buf, version))
    }
}

/// `writeBlockPosition`
pub struct BlockPos;
impl Codec<Vector3i> for BlockPos {
    fn write(value: &Vector3i, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        value.serialize_block_position(buf, version);
        Ok(())
    }
    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<Vector3i> {
        Vector3i::deserialize_block_position(buf, version)
    }
}

/// `writeTag`: a compound in network format, kept as its bytes.
pub struct NetworkNbt;
impl Codec<Vec<u8>> for NetworkNbt {
    fn write(value: &Vec<u8>, buf: &mut BytesMut, _: i32) -> ProtocolResult<()> {
        write_network_nbt_compound_raw(buf, value);
        Ok(())
    }
    fn read(buf: &mut Bytes, _: i32) -> ProtocolResult<Vec<u8>> {
        read_network_nbt_compound_raw(buf)
    }
}
/// For data that many packets share
impl Codec<Bytes> for NetworkNbt {
    fn write(value: &Bytes, buf: &mut BytesMut, _: i32) -> ProtocolResult<()> {
        write_network_nbt_compound_raw(buf, value);
        Ok(())
    }
    fn read(buf: &mut Bytes, _: i32) -> ProtocolResult<Bytes> {
        read_network_nbt_compound_raw(buf).map(Bytes::from)
    }
}

/// `writeTag` of any type, kept as its bytes
pub struct NetworkTag;
impl Codec<Vec<u8>> for NetworkTag {
    fn write(value: &Vec<u8>, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        NetworkNbt::write(value, buf, version)
    }
    fn read(buf: &mut Bytes, _: i32) -> ProtocolResult<Vec<u8>> {
        read_network_nbt_raw(buf)
    }
}

/// `writeByteArray` and `writeByteBuf`
pub struct ByteArray;
impl Codec<Vec<u8>> for ByteArray {
    fn write(value: &Vec<u8>, buf: &mut BytesMut, _: i32) -> ProtocolResult<()> {
        buf.write_byte_array(value);
        Ok(())
    }
    fn read(buf: &mut Bytes, _: i32) -> ProtocolResult<Vec<u8>> {
        buf.read_byte_array()
    }
}

/// A string of at most `MAX` bytes. `readStringMaxLen`.
pub struct MaxString<const MAX: usize>;
impl<const MAX: usize> Codec<String> for MaxString<MAX> {
    fn write(value: &String, buf: &mut BytesMut, _: i32) -> ProtocolResult<()> {
        buf.write_string(value);
        Ok(())
    }
    fn read(buf: &mut Bytes, _: i32) -> ProtocolResult<String> {
        buf.read_string_max(MAX)
    }
}

/// `writeOptional` around another codec
pub struct Opt<C>(PhantomData<C>);
impl<T, C: Codec<T>> Codec<Option<T>> for Opt<C> {
    fn write(value: &Option<T>, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        write_optional(buf, value.as_ref(), |buf, value| C::write(value, buf, version))
    }
    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<Option<T>> {
        read_optional(buf, |buf| C::read(buf, version))
    }
}

/// [`Opt`], but the versions before 2193 say twice whether the value is there.
pub struct TwiceOpt<C>(PhantomData<C>);
impl<T, C: Codec<T>> Codec<Option<T>> for TwiceOpt<C> {
    fn write(value: &Option<T>, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        if version < 2193 {
            buf.write_bool(true);
        }
        Opt::<C>::write(value, buf, version)
    }
    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<Option<T>> {
        if version < 2193 && !buf.read_bool()? {
            return Ok(None);
        }
        Opt::<C>::read(buf, version)
    }
}

/// A value that may be missing since version `SINCE`. The versions before need it.
pub struct OptSince<const SINCE: i32, C = Own>(PhantomData<C>);
impl<T, C: Codec<T>, const SINCE: i32> Codec<Option<T>> for OptSince<SINCE, C> {
    fn write(value: &Option<T>, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        if version >= SINCE {
            return Opt::<C>::write(value, buf, version);
        }
        let value = value
            .as_ref()
            .ok_or_else(|| ProtocolError::SerializeError(format!("a value is missing, version {version} needs it")))?;
        C::write(value, buf, version)
    }
    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<Option<T>> {
        if version >= SINCE {
            Opt::<C>::read(buf, version)
        } else {
            C::read(buf, version).map(Some)
        }
    }
}

/// A list with the length as `writeIntLE`, with at most `MAX` entries
pub struct LeList<C, const MAX: usize = { limits::LIST }>(PhantomData<C>);
impl<T, C: Codec<T>, const MAX: usize> Codec<Vec<T>> for LeList<C, MAX> {
    fn write(value: &Vec<T>, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        buf.put_u32_le(value.len() as u32);
        value.iter().try_for_each(|entry| C::write(entry, buf, version))
    }
    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<Vec<T>> {
        let len = check_len(u32::read(buf, version)? as usize, MAX)?;
        read_entries(buf, len, |buf| C::read(buf, version))
    }
}

/// `writeArray` around another codec, with at most `MAX` entries
pub struct List<C, const MAX: usize = { limits::LIST }>(PhantomData<C>);
impl<T, C: Codec<T>, const MAX: usize> Codec<Vec<T>> for List<C, MAX> {
    fn write(value: &Vec<T>, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        write_list(buf, value, |buf, entry| C::write(entry, buf, version))
    }
    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<Vec<T>> {
        let len = read_len(buf, MAX)?;
        read_entries(buf, len, |buf| C::read(buf, version))
    }
}

/// The type's own way, inside of another codec: `Opt<Own>` is `Option<T>` again.
pub struct Own;
impl<T: Wire> Codec<T> for Own {
    fn write(value: &T, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        value.write(buf, version)
    }
    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<T> {
        T::read(buf, version)
    }
}

/// A whole packet inside of another one
pub struct Packet;
impl<T: VersionedPacket> Codec<T> for Packet {
    fn write(value: &T, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        value.serialize(buf, version)
    }
    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<T> {
        T::deserialize(buf, version)
    }
}

/// What a packet that is written with the derives needs.
pub(crate) mod prelude {
    pub(crate) use super::wire_enum;
    pub use super::Wire;
    pub use crate::types::{Vector2f, Vector3f, Vector3i};
    pub use bedrock_protocol_macros::{BedrockPacket, Wire};
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_length_without_its_entries_fails_without_reserving_memory() {
        let mut huge = BytesMut::new();
        huge.write_unsigned_var_int(u32::MAX);
        assert!(<Vec<String>>::read(&mut huge.clone().freeze(), 2169).is_err());
        assert!(<List<BlockPos> as Codec<_>>::read(&mut huge.clone().freeze(), 2169).is_err());
        assert!(String::read(&mut huge.clone().freeze(), 2169).is_err());
        assert!(<ByteArray as Codec<_>>::read(&mut huge.freeze(), 2169).is_err());
    }

    #[test]
    fn a_missing_byte_is_an_error() {
        let empty = || Bytes::from_static(&[1]);
        assert!(<I32Le as Codec<i32>>::read(&mut empty(), 0).is_err());
        assert!(f64::read(&mut empty(), 0).is_err());
        assert!(<Option<u16>>::read(&mut empty(), 0).is_err());
    }
}
