//! Turns values into the hashes that vanilla's `HashOps` makes of them
//!
//! Ported from: org/geysermc/geyser/item/hashing/MinecraftHashEncoder.java
//! Ported from: org/geysermc/geyser/item/hashing/MinecraftHasher.java

use geyserite_protocol_java::data::NbtComponentSerializer;
use nbtx::Value;

const TAG_MAP_START: u8 = 2;
const TAG_MAP_END: u8 = 3;
const TAG_LIST_START: u8 = 4;
const TAG_LIST_END: u8 = 5;
const TAG_BYTE: u8 = 6;
const TAG_SHORT: u8 = 7;
const TAG_INT: u8 = 8;
const TAG_LONG: u8 = 9;
const TAG_FLOAT: u8 = 10;
const TAG_DOUBLE: u8 = 11;
const TAG_STRING: u8 = 12;
const TAG_BOOLEAN: u8 = 13;
const TAG_BYTE_ARRAY_START: u8 = 14;
const TAG_BYTE_ARRAY_END: u8 = 15;
const TAG_INT_ARRAY_START: u8 = 16;
const TAG_INT_ARRAY_END: u8 = 17;
const TAG_LONG_ARRAY_START: u8 = 18;
const TAG_LONG_ARRAY_END: u8 = 19;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HashCode(pub i32);

impl HashCode {
    /// Hashes the tag of a type and what follows it. All numbers are little-endian.
    fn of(parts: &[&[u8]]) -> Self {
        Self(crc32c(parts) as i32)
    }

    fn bytes(self) -> [u8; 4] {
        self.0.to_le_bytes()
    }
}

/// CRC-32C, as Guava's `Hashing.crc32c()` calculates it
fn crc32c(parts: &[&[u8]]) -> u32 {
    const REVERSED_POLYNOMIAL: u32 = 0x82F6_3B78;
    let mut crc = u32::MAX;
    for byte in parts.iter().copied().flatten() {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (REVERSED_POLYNOMIAL & mask);
        }
    }
    !crc
}

/// Something that is hashed on its own, without looking anything up
pub trait MinecraftHash {
    fn hash_code(&self) -> HashCode;
}

impl MinecraftHash for HashCode {
    fn hash_code(&self) -> HashCode {
        *self
    }
}

macro_rules! hash_numbers {
    ($($number:ty = $tag:ident),*) => {$(
        impl MinecraftHash for $number {
            fn hash_code(&self) -> HashCode {
                HashCode::of(&[&[$tag], &self.to_le_bytes()])
            }
        }
    )*};
}
hash_numbers!(i8 = TAG_BYTE, i16 = TAG_SHORT, i32 = TAG_INT, i64 = TAG_LONG, f32 = TAG_FLOAT, f64 = TAG_DOUBLE);

impl MinecraftHash for bool {
    fn hash_code(&self) -> HashCode {
        HashCode::of(&[&[TAG_BOOLEAN, u8::from(*self)]])
    }
}

impl MinecraftHash for str {
    fn hash_code(&self) -> HashCode {
        let units: Vec<u8> = self.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let length = (units.len() / 2) as i32;
        HashCode::of(&[&[TAG_STRING], &length.to_le_bytes(), &units])
    }
}

impl MinecraftHash for String {
    fn hash_code(&self) -> HashCode {
        self.as_str().hash_code()
    }
}

impl<T: MinecraftHash + ?Sized> MinecraftHash for &T {
    fn hash_code(&self) -> HashCode {
        (*self).hash_code()
    }
}

/// `NBT_MAP`, `NBT_LIST` and everything that can be in them
impl MinecraftHash for Value {
    fn hash_code(&self) -> HashCode {
        match self {
            Value::Byte(value) => value.hash_code(),
            Value::Short(value) => value.hash_code(),
            Value::Int(value) => value.hash_code(),
            Value::Long(value) => value.hash_code(),
            Value::Float(value) => value.hash_code(),
            Value::Double(value) => value.hash_code(),
            Value::String(value) => value.hash_code(),
            Value::ByteArray(bytes) => {
                HashCode::of(&[&[TAG_BYTE_ARRAY_START], bytes, &[TAG_BYTE_ARRAY_END]])
            }
            Value::IntArray(ints) => int_array(ints),
            Value::LongArray(longs) => {
                let bytes: Vec<u8> = longs.iter().flat_map(|long| long.to_le_bytes()).collect();
                HashCode::of(&[&[TAG_LONG_ARRAY_START], &bytes, &[TAG_LONG_ARRAY_END]])
            }
            Value::Compound(map) => {
                hash_map(map.iter().map(|(key, value)| (key.hash_code(), value.hash_code())))
            }
            Value::EmptyList(_) => hash_list(std::iter::empty()),
            Value::List(values) => hash_list(
                values.iter().map(|value| NbtComponentSerializer::unwrap_list_element(value).hash_code()),
            ),
        }
    }
}

pub fn int_array(ints: &[i32]) -> HashCode {
    let bytes: Vec<u8> = ints.iter().flat_map(|int| int.to_le_bytes()).collect();
    HashCode::of(&[&[TAG_INT_ARRAY_START], &bytes, &[TAG_INT_ARRAY_END]])
}

/// The hash of a key, which always has a namespace
pub fn key(key: &str) -> HashCode {
    if key.contains(':') {
        key.hash_code()
    } else {
        format!("minecraft:{key}").hash_code()
    }
}

/// The hash of a component that has no data
pub fn unit() -> HashCode {
    hash_map([])
}

pub fn hash_list(hashes: impl IntoIterator<Item = HashCode>) -> HashCode {
    let bytes: Vec<u8> = hashes.into_iter().flat_map(HashCode::bytes).collect();
    HashCode::of(&[&[TAG_LIST_START], &bytes, &[TAG_LIST_END]])
}

/// The entries are sorted by their unsigned hashes
pub fn hash_map(entries: impl IntoIterator<Item = (HashCode, HashCode)>) -> HashCode {
    let mut entries: Vec<_> = entries.into_iter().collect();
    entries.sort_unstable_by_key(|(key, value)| (key.0 as u32, value.0 as u32));
    let bytes: Vec<u8> =
        entries.into_iter().flat_map(|(key, value)| [key.bytes(), value.bytes()].concat()).collect();
    HashCode::of(&[&[TAG_MAP_START], &bytes, &[TAG_MAP_END]])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrays_are_no_lists() {
        // The tag of the start, the elements and the tag of the end
        let expected = |bytes: &[u8]| HashCode::of(&[bytes]);
        assert_eq!(Value::ByteArray(vec![1, 255]).hash_code(), expected(&[14, 1, 255, 15]));
        assert_eq!(Value::IntArray(vec![1, -1]).hash_code(), expected(&[16, 1, 0, 0, 0, 255, 255, 255, 255, 17]));
        assert_eq!(Value::LongArray(vec![2]).hash_code(), expected(&[18, 2, 0, 0, 0, 0, 0, 0, 0, 19]));
    }

    #[test]
    fn lists_have_the_hashes_of_all_their_elements() {
        let list = |values: Vec<Value>| Value::List(values).hash_code();
        let array = Value::IntArray(vec![1]);
        let text = Value::String("a".to_string());
        assert_eq!(list(vec![array.clone()]), hash_list([array.hash_code()].into_iter()));
        // NBT can only store different types if they are wrapped, vanilla hashes what is inside
        let wrapped = |value: &Value| Value::Compound([(String::new(), value.clone())].into());
        let expected = hash_list([array.hash_code(), text.hash_code()].into_iter());
        assert_eq!(list(vec![wrapped(&array), wrapped(&text)]), expected);
    }
}
