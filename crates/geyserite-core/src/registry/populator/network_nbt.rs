//! Reading the NBT files in our resources, and writing NBT the way Bedrock wants it in packets
//!
//! Ints and longs of the network format are zigzag VarInts, also the entries of arrays and the
//! numbers that count the entries. Lengths of text are plain VarInts.
//!
//! No Java counterpart: Geyser gets this from the library org.cloudburstmc.nbt.

use std::io::Read;

use flate2::read::GzDecoder;
use valence_nbt::{Compound, List, Value};

use super::read_resource;

/// Reads a compressed file, given by its path in the repository
pub fn read_gzip_nbt(path: &str) -> Result<Compound, String> {
    read_compound(path, &mut unzip(path)?.as_slice())
}

/// Reads a compressed file that only has one list of compounds, given by its path in the repository
///
/// Each compound is freed before the next one is read. All those of a block palette together need
/// seven times the memory of the file.
pub fn read_gzip_nbt_list<T>(
    path: &str,
    name: &str,
    mut read: impl FnMut(Compound) -> Result<T, String>,
) -> Result<Vec<T>, String> {
    /// The type of a compound and the length of its name
    const UNNAMED_COMPOUND: [u8; 3] = [10, 0, 0];

    let mut bytes = unzip(path)?;
    let start = [&UNNAMED_COMPOUND, &[9][..], &(name.len() as u16).to_be_bytes(), name.as_bytes(), &[10]].concat();
    let length = bytes.strip_prefix(&*start).and_then(|rest| rest.first_chunk());
    let length = i32::from_be_bytes(*length.ok_or_else(|| format!("{path} doesn't start with the list {name}"))?);

    let mut position = start.len() + size_of::<i32>();
    let mut entries = Vec::with_capacity(length.max(0) as usize);
    for _ in 0..length {
        // Entries of a list have no type and no name, but the library wants them. They fit in front
        // of the entry, as what is there has been read already.
        position -= UNNAMED_COMPOUND.len();
        bytes[position..][..UNNAMED_COMPOUND.len()].copy_from_slice(&UNNAMED_COMPOUND);
        let mut rest = &bytes[position..];
        let entry = read_compound(path, &mut rest)?;
        position = bytes.len() - rest.len();
        entries.push(read(entry)?);
    }
    match bytes[position..] {
        [0] => Ok(entries),
        _ => Err(format!("{path} has more than the list {name}")),
    }
}

fn unzip(path: &str) -> Result<Vec<u8>, String> {
    let compressed = read_resource(path)?;
    // The file ends with the size of what is in it, so the buffer doesn't have to grow
    let size = compressed.last_chunk().map_or(0, |size| u32::from_le_bytes(*size));
    let mut bytes = Vec::with_capacity(size as usize);
    GzDecoder::new(compressed.as_slice())
        .read_to_end(&mut bytes)
        .map_err(|error| format!("Bad compression of {path}: {error}"))?;
    Ok(bytes)
}

fn read_compound(path: &str, bytes: &mut &[u8]) -> Result<Compound, String> {
    valence_nbt::from_binary::<String>(bytes)
        .map(|(compound, _name)| compound)
        .map_err(|error| format!("Bad NBT in {path}: {error}"))
}

pub fn to_network_nbt(compound: &Compound) -> Vec<u8> {
    let mut buf = vec![tag_type(&Value::Compound(Compound::new()))];
    write_varint(&mut buf, 0); // The root has no name
    write_compound(&mut buf, compound);
    buf
}

fn write_compound(buf: &mut Vec<u8>, compound: &Compound) {
    for (name, value) in compound {
        buf.push(tag_type(value));
        write_string(buf, name);
        write_value(buf, value);
    }
    buf.push(0);
}

fn write_value(buf: &mut Vec<u8>, value: &Value) {
    match value {
        Value::Byte(value) => buf.push(*value as u8),
        Value::Short(value) => buf.extend(value.to_le_bytes()),
        Value::Int(value) => write_int(buf, *value),
        Value::Long(value) => write_long(buf, *value),
        Value::Float(value) => buf.extend(value.to_le_bytes()),
        Value::Double(value) => buf.extend(value.to_le_bytes()),
        Value::String(value) => write_string(buf, value),
        Value::List(list) => write_list(buf, list),
        Value::Compound(compound) => write_compound(buf, compound),
        Value::ByteArray(array) => write_byte_array(buf, array),
        Value::IntArray(array) => write_int_array(buf, array),
        Value::LongArray(array) => write_long_array(buf, array),
    }
}

fn write_list(buf: &mut Vec<u8>, list: &List) {
    match list {
        List::End => write_entries::<()>(buf, 0, &[], |_, _| {}),
        List::Byte(entries) => write_entries(buf, 1, entries, |buf, it| buf.push(*it as u8)),
        List::Short(entries) => write_entries(buf, 2, entries, |buf, it| buf.extend(it.to_le_bytes())),
        List::Int(entries) => write_entries(buf, 3, entries, |buf, it| write_int(buf, *it)),
        List::Long(entries) => write_entries(buf, 4, entries, |buf, it| write_long(buf, *it)),
        List::Float(entries) => write_entries(buf, 5, entries, |buf, it| buf.extend(it.to_le_bytes())),
        List::Double(entries) => write_entries(buf, 6, entries, |buf, it| buf.extend(it.to_le_bytes())),
        List::ByteArray(entries) => write_entries(buf, 7, entries, |buf, it| write_byte_array(buf, it)),
        List::String(entries) => write_entries(buf, 8, entries, |buf, it| write_string(buf, it)),
        List::List(entries) => write_entries(buf, 9, entries, write_list),
        List::Compound(entries) => write_entries(buf, 10, entries, write_compound),
        List::IntArray(entries) => write_entries(buf, 11, entries, |buf, it| write_int_array(buf, it)),
        List::LongArray(entries) => write_entries(buf, 12, entries, |buf, it| write_long_array(buf, it)),
    }
}

fn write_entries<T>(buf: &mut Vec<u8>, tag: u8, entries: &[T], write: impl Fn(&mut Vec<u8>, &T)) {
    buf.push(tag);
    write_int(buf, entries.len() as i32);
    for entry in entries {
        write(buf, entry);
    }
}

fn write_byte_array(buf: &mut Vec<u8>, array: &[i8]) {
    write_int(buf, array.len() as i32);
    buf.extend(array.iter().map(|it| *it as u8));
}

fn write_int_array(buf: &mut Vec<u8>, array: &[i32]) {
    write_int(buf, array.len() as i32);
    array.iter().for_each(|it| write_int(buf, *it));
}

fn write_long_array(buf: &mut Vec<u8>, array: &[i64]) {
    write_int(buf, array.len() as i32);
    array.iter().for_each(|it| write_long(buf, *it));
}

fn write_string(buf: &mut Vec<u8>, value: &str) {
    write_varint(buf, value.len() as u64);
    buf.extend(value.as_bytes());
}

fn write_int(buf: &mut Vec<u8>, value: i32) {
    write_varint(buf, u64::from(((value << 1) ^ (value >> 31)) as u32));
}

fn write_long(buf: &mut Vec<u8>, value: i64) {
    write_varint(buf, ((value << 1) ^ (value >> 63)) as u64);
}

fn write_varint(buf: &mut Vec<u8>, mut value: u64) {
    while value >= 0x80 {
        buf.push(value as u8 | 0x80);
        value >>= 7;
    }
    buf.push(value as u8);
}

fn tag_type(value: &Value) -> u8 {
    match value {
        Value::Byte(_) => 1,
        Value::Short(_) => 2,
        Value::Int(_) => 3,
        Value::Long(_) => 4,
        Value::Float(_) => 5,
        Value::Double(_) => 6,
        Value::ByteArray(_) => 7,
        Value::String(_) => 8,
        Value::List(_) => 9,
        Value::Compound(_) => 10,
        Value::IntArray(_) => 11,
        Value::LongArray(_) => 12,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn written(value: Value) -> Vec<u8> {
        let mut buf = Vec::new();
        write_value(&mut buf, &value);
        buf
    }

    #[test]
    fn lists_read_one_by_one_are_the_same() {
        for (path, name) in [
            ("resources/bedrock/block_palette.26_70.nbt", "blocks"),
            ("resources/mappings/blocks.nbt", "bedrock_mappings"),
        ] {
            let entries = read_gzip_nbt_list(path, name, Ok).unwrap();
            let whole = read_gzip_nbt(path).unwrap();
            assert!(entries.len() > 10_000);
            assert!(whole.get(name) == Some(&Value::List(List::Compound(entries))), "{path}");
            assert!(read_gzip_nbt_list(path, "other", Ok).is_err());
        }
    }

    #[test]
    fn numbers_are_zigzag_varints() {
        assert_eq!(written(Value::Int(2)), [4]);
        assert_eq!(written(Value::Int(-1)), [1]);
        assert_eq!(written(Value::Int(i32::MIN)), [0xFF, 0xFF, 0xFF, 0xFF, 0x0F]);
        assert_eq!(written(Value::Long(-65)), [0x81, 1]);
        assert_eq!(written(Value::Short(1)), [1, 0]);
    }

    #[test]
    fn lists_have_the_type_and_the_count_of_their_entries() {
        assert_eq!(written(Value::List(List::Compound(vec![Compound::new(); 2]))), [10, 4, 0, 0]);
        assert_eq!(written(Value::List(List::End)), [0, 0]);
        let nested = List::List(vec![List::Int(vec![3]), List::End]);
        assert_eq!(written(Value::List(nested)), [9, 4, 3, 2, 6, 0, 0]);
    }

    #[test]
    fn entries_of_arrays_are_written_like_single_numbers() {
        assert_eq!(written(Value::ByteArray(vec![3, -1])), [4, 3, 0xFF]);
        assert_eq!(written(Value::IntArray(vec![0xA0, -1])), [4, 0xC0, 2, 1]);
        assert_eq!(written(Value::LongArray(vec![3, -65])), [4, 6, 0x81, 1]);

        let mut compound = Compound::new();
        compound.insert("ints", Value::IntArray(vec![0xA0, 0x65, 0x40]));
        compound.insert("longs", Value::LongArray(vec![i64::MIN, 1]));
        let nbt = to_network_nbt(&compound);
        let mut buf = bytes::Bytes::from(nbt.clone());
        let read = bedrock_protocol_rs::types::nbt::read_network_nbt_compound_raw(&mut buf);
        assert_eq!((read.unwrap(), buf.len()), (nbt, 0));
    }

    #[test]
    fn compounds_have_names_and_an_end() {
        let mut compound = Compound::new();
        compound.insert("a", Value::Byte(1));
        assert_eq!(to_network_nbt(&compound), [10, 0, 1, 1, b'a', 1, 0]);
    }
}
