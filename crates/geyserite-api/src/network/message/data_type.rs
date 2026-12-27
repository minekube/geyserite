//! The types of values that a message can have
//!
//! Ported from: org/geysermc/geyser/api/network/message/DataType.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/network/message/DataType.java

use super::{MessageBuffer, MessageCodec};
use crate::network::BoxError;

/// Something that a message can read and write. Extensions can implement it for their own types.
pub trait DataType {
    type Value;

    fn read<B: MessageBuffer, C: MessageCodec<B>>(&self, codec: &C, buffer: &mut B) -> Result<Self::Value, BoxError>;

    fn write<B: MessageBuffer, C: MessageCodec<B>>(&self, codec: &C, buffer: &mut B, value: &Self::Value);
}

macro_rules! data_types {
    ($($(#[$doc:meta])* $name:ident: $value:ty, $read:ident, $write:ident $(, $deref:tt)?;)*) => {$(
        $(#[$doc])*
        #[derive(Debug, Clone, Copy)]
        #[allow(non_camel_case_types, clippy::upper_case_acronyms, reason = "the names are those of Java")]
        pub struct $name;

        impl DataType for $name {
            type Value = $value;

            fn read<B: MessageBuffer, C: MessageCodec<B>>(&self, codec: &C, buffer: &mut B) -> Result<$value, BoxError> {
                codec.$read(buffer)
            }

            fn write<B: MessageBuffer, C: MessageCodec<B>>(&self, codec: &C, buffer: &mut B, value: &$value) {
                codec.$write(buffer, $($deref)? value);
            }
        }
    )*};
}

data_types! {
    BOOLEAN: bool, read_boolean, write_boolean, *;
    BYTE: i8, read_byte, write_byte, *;
    SHORT: i16, read_short, write_short, *;
    INT: i32, read_int, write_int, *;
    FLOAT: f32, read_float, write_float, *;
    DOUBLE: f64, read_double, write_double, *;
    LONG: i64, read_long, write_long, *;
    /// A number that needs fewer bytes the closer it is to zero, as Bedrock Edition writes it. The
    /// VarInts of Java Edition are [`UNSIGNED_VAR_INT`].
    VAR_INT: i32, read_var_int, write_var_int, *;
    UNSIGNED_VAR_INT: u32, read_unsigned_var_int, write_unsigned_var_int, *;
    VAR_LONG: i64, read_var_long, write_var_long, *;
    UNSIGNED_VAR_LONG: u64, read_unsigned_var_long, write_unsigned_var_long, *;
    STRING: String, read_string, write_string;
    UUID: uuid::Uuid, read_uuid, write_uuid, *;
}

/// A value that may be missing, after a boolean that says so
#[derive(Debug, Clone, Copy)]
pub struct OptionalType<D>(D);

pub fn optional<D: DataType>(data_type: D) -> OptionalType<D> {
    OptionalType(data_type)
}

impl<D: DataType> DataType for OptionalType<D> {
    type Value = Option<D::Value>;

    fn read<B: MessageBuffer, C: MessageCodec<B>>(&self, codec: &C, buffer: &mut B) -> Result<Self::Value, BoxError> {
        if codec.read_boolean(buffer)? {
            self.0.read(codec, buffer).map(Some)
        } else {
            Ok(None)
        }
    }

    fn write<B: MessageBuffer, C: MessageCodec<B>>(&self, codec: &C, buffer: &mut B, value: &Self::Value) {
        codec.write_boolean(buffer, value.is_some());
        if let Some(value) = value {
            self.0.write(codec, buffer, value);
        }
    }
}

/// Any number of values, after how many they are
#[derive(Debug, Clone, Copy)]
pub struct ListType<D>(D);

pub fn list<D: DataType>(data_type: D) -> ListType<D> {
    ListType(data_type)
}

impl<D: DataType> DataType for ListType<D> {
    type Value = Vec<D::Value>;

    fn read<B: MessageBuffer, C: MessageCodec<B>>(&self, codec: &C, buffer: &mut B) -> Result<Self::Value, BoxError> {
        let size = codec.read_unsigned_var_int(buffer)?;
        if size > i32::MAX as u32 {
            return Err(format!("The received list size ({size}) is longer than any list").into());
        }
        let mut list = Vec::with_capacity((size as usize).min(buffer.length())); // A client can claim any size
        for _ in 0..size {
            list.push(self.0.read(codec, buffer)?);
        }
        Ok(list)
    }

    fn write<B: MessageBuffer, C: MessageCodec<B>>(&self, codec: &C, buffer: &mut B, value: &Self::Value) {
        codec.write_unsigned_var_int(buffer, value.len() as u32);
        for element in value {
            self.0.write(codec, buffer, element);
        }
    }
}
