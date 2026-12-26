//! How the fields of plain packets look in bytes
//!
//! Most small packets are just a row of fields. The `packet!` macro writes the reader and the
//! writer for them, so both always have the same order.

use bytes::{Buf, BufMut, Bytes, BytesMut};
use nbtx::Value as NbtValue;

use super::clientbound::{
    read_component, read_compound_tag, read_lp_vec3, write_component, write_lp_vec3,
    write_nullable_nbt, BlockPos, MessageSignature,
};
use crate::data::level::LightUpdateData;
use crate::data::recipe::RecipeDisplayData;
use crate::data::{BlockParticleInfo, Particle, Sound, SwingAnimation, WeightedList};
use crate::error::Result;
use crate::packet::{
    read_bool, read_byte_array_max, read_list_max, read_nullable, read_string_max, read_uuid,
    read_varint, write_bool, write_byte_array, write_list, write_nullable, write_string,
    write_uuid, write_varint,
};

/// One format of a field
pub trait Wire {
    type Value;

    fn read(buf: &mut Bytes) -> Result<Self::Value>;
    fn write(buf: &mut BytesMut, value: &Self::Value);
}

macro_rules! wire {
    ($($(#[$doc:meta])* $name:ident: $value:ty, $read:expr, $write:expr;)*) => {$(
        $(#[$doc])*
        pub struct $name;

        impl Wire for $name {
            type Value = $value;

            fn read(buf: &mut Bytes) -> Result<$value> {
                $read(buf)
            }

            fn write(buf: &mut BytesMut, value: &$value) {
                $write(buf, value)
            }
        }
    )*};
}

/// The byte of an angle in degrees. An angle over half a turn is negative, like after `(byte)` in Java.
pub(crate) fn angle_to_byte(degrees: f32) -> i8 {
    (degrees * 256.0 / 360.0) as i32 as i8
}

wire! {
    VarInt: i32, read_varint, |buf, value: &i32| write_varint(buf, *value);
    Int: i32, |buf: &mut Bytes| Ok(buf.try_get_i32()?), |buf: &mut BytesMut, value: &i32| buf.put_i32(*value);
    Long: i64, |buf: &mut Bytes| Ok(buf.try_get_i64()?), |buf: &mut BytesMut, value: &i64| buf.put_i64(*value);
    Float: f32, |buf: &mut Bytes| Ok(buf.try_get_f32()?), |buf: &mut BytesMut, value: &f32| buf.put_f32(*value);
    Double: f64, |buf: &mut Bytes| Ok(buf.try_get_f64()?), |buf: &mut BytesMut, value: &f64| buf.put_f64(*value);
    /// Degrees, a full turn is 256
    Angle: f32, |buf: &mut Bytes| Ok(f32::from(buf.try_get_i8()?) * 360.0 / 256.0), |buf: &mut BytesMut, value: &f32| buf.put_i8(angle_to_byte(*value));
    LpVec3: (f64, f64, f64), read_lp_vec3, |buf, value: &(f64, f64, f64)| write_lp_vec3(buf, value.0, value.1, value.2);
    Bool: bool, read_bool, |buf, value: &bool| write_bool(buf, *value);
    Id: uuid::Uuid, read_uuid, |buf, value: &uuid::Uuid| write_uuid(buf, *value);
    /// A text component as JSON
    Component: String, read_component, |buf, value: &String| write_component(buf, value);
    /// A compound tag, or a single zero byte if there is none
    CompoundTag: Option<NbtValue>, read_compound_tag, |buf, value: &Option<NbtValue>| write_nullable_nbt(buf, value.as_ref());
    /// Ported from: `Difficulty.from`, which has a value for every id
    Difficulty: i32, |buf| Ok(read_varint(buf)?.rem_euclid(4)), |buf, value: &i32| write_varint(buf, *value);
}

/// A string with at most `MAX` characters
pub struct Text<const MAX: usize = 32767>;

impl<const MAX: usize> Wire for Text<MAX> {
    type Value = String;

    fn read(buf: &mut Bytes) -> Result<String> {
        read_string_max(buf, MAX)
    }

    fn write(buf: &mut BytesMut, value: &String) {
        write_string(buf, value);
    }
}

/// At most `MAX` bytes
pub struct ByteArray<const MAX: usize = { usize::MAX }>;

impl<const MAX: usize> Wire for ByteArray<MAX> {
    type Value = Vec<u8>;

    fn read(buf: &mut Bytes) -> Result<Vec<u8>> {
        read_byte_array_max(buf, MAX)
    }

    fn write(buf: &mut BytesMut, value: &Vec<u8>) {
        write_byte_array(buf, value);
    }
}

/// A value that may be missing
pub struct Nullable<T>(std::marker::PhantomData<T>);

impl<T: Wire> Wire for Nullable<T> {
    type Value = Option<T::Value>;

    fn read(buf: &mut Bytes) -> Result<Self::Value> {
        read_nullable(buf, T::read)
    }

    fn write(buf: &mut BytesMut, value: &Self::Value) {
        write_nullable(buf, value.as_ref(), T::write);
    }
}

/// A list with at most `MAX` elements
pub struct List<T, const MAX: usize = { usize::MAX }>(std::marker::PhantomData<T>);

impl<T: Wire, const MAX: usize> Wire for List<T, MAX> {
    type Value = Vec<T::Value>;

    fn read(buf: &mut Bytes) -> Result<Self::Value> {
        read_list_max(buf, MAX, T::read)
    }

    fn write(buf: &mut BytesMut, value: &Self::Value) {
        write_list(buf, value, T::write);
    }
}

/// Values with a chance each
pub struct Weighted<T>(std::marker::PhantomData<T>);

impl<T: Wire> Wire for Weighted<T> {
    type Value = WeightedList<T::Value>;

    fn read(buf: &mut Bytes) -> Result<Self::Value> {
        WeightedList::read(buf, T::read)
    }

    fn write(buf: &mut BytesMut, value: &Self::Value) {
        value.write(buf, T::write);
    }
}

/// Types that already know their own format
macro_rules! own_format {
    ($($name:ident),*) => {$(
        impl Wire for $name {
            type Value = Self;

            fn read(buf: &mut Bytes) -> Result<Self> {
                $name::read(buf)
            }

            fn write(buf: &mut BytesMut, value: &Self) {
                value.write(buf);
            }
        }
    )*};
}

own_format!(
    BlockParticleInfo,
    BlockPos,
    LightUpdateData,
    MessageSignature,
    Particle,
    RecipeDisplayData,
    Sound,
    SwingAnimation
);

/// A struct whose fields follow each other
macro_rules! fields {
    ($($(#[$doc:meta])* struct $name:ident { $($(#[$field_doc:meta])* $field:ident: $format:ty),* $(,)? })*) => {$(
        $(#[$doc])*
        #[derive(Debug, Clone)]
        pub struct $name {
            $($(#[$field_doc])* pub $field: <$format as $crate::packets::wire::Wire>::Value,)*
        }

        impl $crate::packets::wire::Wire for $name {
            type Value = Self;

            #[allow(unused_variables, reason = "a packet can have no fields")]
            fn read(buf: &mut bytes::Bytes) -> $crate::error::Result<Self> {
                Ok(Self { $($field: <$format as $crate::packets::wire::Wire>::read(buf)?,)* })
            }

            #[allow(unused_variables, reason = "a packet can have no fields")]
            fn write(buf: &mut bytes::BytesMut, value: &Self) {
                $(<$format as $crate::packets::wire::Wire>::write(buf, &value.$field);)*
            }
        }
    )*};
}

/// A packet whose fields follow each other
macro_rules! packet {
    ($($(#[$doc:meta])* struct $name:ident { $($fields:tt)* })*) => {$(
        $crate::packets::wire::fields! { $(#[$doc])* struct $name { $($fields)* } }

        impl $crate::registry::MinecraftPacket for $name {
            fn serialize(&self, buf: &mut bytes::BytesMut) {
                <Self as $crate::packets::wire::Wire>::write(buf, self);
            }

            fn deserialize(buf: &mut bytes::Bytes) -> $crate::error::Result<Self> {
                <Self as $crate::packets::wire::Wire>::read(buf)
            }
        }
    )*};
}

/// An enum that is written as its position. Like `VALUES[id]` in Java, other ids fail.
macro_rules! ordinal {
    ($($(#[$doc:meta])* enum $name:ident { $($value:ident),* $(,)? })*) => {$(
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum $name {
            $($value),*
        }

        impl $crate::packets::wire::Wire for $name {
            type Value = Self;

            fn read(buf: &mut bytes::Bytes) -> $crate::error::Result<Self> {
                $crate::packet::read_enum(buf, stringify!($name), |id| {
                    $crate::packet::by_ordinal(id, &[$(Self::$value),*])
                })
            }

            fn write(buf: &mut bytes::BytesMut, value: &Self) {
                $crate::packet::write_varint(buf, *value as i32);
            }
        }
    )*};
}

pub(crate) use {fields, ordinal, packet};

#[cfg(test)]
mod tests {
    use super::angle_to_byte;

    #[test]
    fn angles_over_half_a_turn_are_negative_bytes() {
        let bytes = [0.0, 90.0, 180.0, 200.0, 359.9, 360.0, -90.0, -200.0].map(angle_to_byte);
        assert_eq!(bytes, [0, 64, -128, -114, -1, 0, -64, 114]);
    }
}
