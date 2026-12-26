#![expect(const_item_mutation, reason = "every test changes a copy of its own")]

use std::collections::HashMap;
use std::io::Cursor;

use byteorder::BigEndian;
use serde::{Deserialize, Serialize};

use crate::{
    from_be_bytes, from_le_bytes, from_net_bytes,
    ser::{to_be_bytes, to_bytes, to_le_bytes, to_net_bytes},
    FieldType, NbtError, NetworkLittleEndian, Value,
};

const BIG_TEST_NBT: &[u8] = include_bytes!("../test/bigtest.nbt");
const HELLO_WORLD_NBT: &[u8] = include_bytes!("../test/hello_world.nbt");
const PLAYER_NAN_VALUE_NBT: &[u8] = include_bytes!("../test/player_nan_value.nbt");

#[test]
fn read_write_option() {
    #[derive(Serialize, Deserialize, Debug, PartialEq)]
    struct Optional {
        optional: Option<i32>,
        required: String,
    }

    for optional in [None, Some(5)] {
        let written = Optional { optional, required: "there".to_owned() };
        let bytes = to_be_bytes(&written).unwrap();
        let Value::Compound(fields) = from_be_bytes(&mut bytes.as_slice()).unwrap() else { panic!("{bytes:?}") };
        assert_eq!(fields.contains_key("optional"), optional.is_some());
        assert_eq!(from_be_bytes::<Optional, _>(&mut bytes.as_slice()).unwrap(), written);
    }
}

#[test]
fn read_write_all() {
    let value = Value::Compound(HashMap::from([
        ("byte".to_owned(), Value::Byte(42)),
        ("short".to_owned(), Value::Short(42)),
        ("int".to_owned(), Value::Int(42)),
        ("long".to_owned(), Value::Long(42)),
        ("float".to_owned(), Value::Float(42.0)),
        ("double".to_owned(), Value::Double(42.0)),
        ("byte_array".to_owned(), Value::ByteArray(vec![1, 2, 3])),
        (
            "string".to_owned(),
            Value::String("Hello, World!".to_owned()),
        ),
        (
            "list".to_owned(),
            Value::List(vec![
                Value::Compound(HashMap::from([(
                    "name".to_owned(),
                    Value::String("Compound 1".to_owned()),
                )])),
                Value::Compound(HashMap::from([(
                    "name".to_owned(),
                    Value::String("Compound 2".to_owned()),
                )])),
            ]),
        ),
        (
            "compound".to_owned(),
            Value::Compound(HashMap::from([(
                "name".to_owned(),
                Value::String("Compound 3".to_owned()),
            )])),
        ),
    ]));

    let ser = to_net_bytes(&value).unwrap();
    let mut ser_slice = ser.as_slice();
    let ser_le = to_le_bytes(&value).unwrap();
    let mut ser_le_slice = ser_le.as_slice();
    let ser_be = to_be_bytes(&value).unwrap();
    let mut ser_be_slice = ser_be.as_slice();

    from_net_bytes::<Value, _>(&mut ser_slice).unwrap();
    from_le_bytes::<Value, _>(&mut ser_le_slice).unwrap();
    from_be_bytes::<Value, _>(&mut ser_be_slice).unwrap();
}

#[test]
fn read_write_bigtest() {
    #[derive(Deserialize, Serialize, Debug, PartialEq)]
    struct Food {
        name: String,
        value: f32,
    }

    #[derive(Deserialize, Serialize, Debug, PartialEq)]
    struct Nested {
        egg: Food,
        ham: Food,
    }

    #[derive(Deserialize, Serialize, Debug, PartialEq)]
    struct ListCompound {
        #[serde(rename = "created-on")]
        created_on: i64,
        name: String,
    }

    #[derive(Deserialize, Serialize, Debug, PartialEq)]
    struct AllTypes {
        #[serde(rename = "nested compound test")]
        nested: Nested,
        #[serde(rename = "intTest")]
        int_test: i32,
        #[serde(rename = "byteTest")]
        byte_test: i8,
        #[serde(rename = "stringTest")]
        string_test: String,
        #[serde(rename = "listTest (long)")]
        long_list_test: [i64; 5],
        #[serde(rename = "doubleTest")]
        double_test: f64,
        #[serde(rename = "floatTest")]
        float_test: f32,
        #[serde(rename = "longTest")]
        long_test: i64,
        #[serde(rename = "listTest (compound)")]
        compound_list_test: [ListCompound; 2],
        #[serde(
            rename = "byteArrayTest (the first 1000 values of (n*n*255+n*7)%100, starting with n=0 (0, 62, 34, 16, 8, ...))"
        )]
        byte_array_test: Vec<i8>,
        #[serde(rename = "shortTest")]
        short_test: i16,
    }

    let mut big_test_nbt = Cursor::new(BIG_TEST_NBT);
    let decoded: AllTypes = from_be_bytes(&mut big_test_nbt).unwrap();

    let encoded = to_bytes::<BigEndian>(&decoded).unwrap();
    let mut encoded = Cursor::new(encoded.as_slice());
    let _decoded2: AllTypes = from_be_bytes(&mut encoded).unwrap();

    let mut big_test_nbt = Cursor::new(BIG_TEST_NBT);
    let value: Value = from_be_bytes(&mut big_test_nbt).unwrap();

    let value_encoded = to_bytes::<NetworkLittleEndian>(&value).unwrap();
    let mut value_encoded = Cursor::new(value_encoded.as_slice());
    let value_decoded: Value = from_net_bytes(&mut value_encoded).unwrap();
    assert_eq!(value, value_decoded);
}

#[test]
fn read_write_hello_world() {
    #[derive(Deserialize, Serialize, Debug, PartialEq)]
    #[serde(rename = "hello world")]
    struct HelloWorld {
        name: Value,
    }

    let mut copy = Cursor::new(HELLO_WORLD_NBT.to_vec());
    println!("{copy:?}");

    // let decoded: HelloWorld = dbg!(from_be_bytes(&mut HELLO_WORLD_NBT)).unwrap();
    let decoded: Result<HelloWorld, NbtError> = from_be_bytes(&mut copy);
    if let Err(err) = decoded {
        println!("{err:#}");
        panic!("");
    }

    let decoded = decoded.unwrap();

    let encoded = to_be_bytes(&decoded).unwrap();
    assert_eq!(encoded.as_slice(), HELLO_WORLD_NBT);

    let value: Value = from_be_bytes(&mut HELLO_WORLD_NBT).unwrap();
    let value_encoded = to_be_bytes(&value).unwrap();
    let value_decoded: Value = from_be_bytes(&mut value_encoded.as_slice()).unwrap();
    assert_eq!(value, value_decoded);
}

#[test]
fn read_write_player() {
    #[derive(Deserialize, Serialize, Debug, PartialEq)]
    #[serde(rename_all = "PascalCase")]
    #[serde(rename = "")]
    struct Player {
        pos: [f64; 3],
        motion: [f64; 3],
        on_ground: bool,
        death_time: i16,
        air: i16,
        health: i16,
        fall_distance: f32,
        attack_time: i16,
        hurt_time: i16,
        fire: i16,
        rotation: [f32; 2],
    }

    let decoded: Player = from_be_bytes(&mut PLAYER_NAN_VALUE_NBT).unwrap();
    let encoded = to_be_bytes(&decoded).unwrap();
    let decoded2: Player = from_be_bytes(&mut encoded.as_slice()).unwrap();

    let _value: Value = from_be_bytes(&mut PLAYER_NAN_VALUE_NBT).unwrap();
    let value_encoded = to_be_bytes(&decoded2).unwrap();
    let _value_decoded: Value = from_be_bytes(&mut value_encoded.as_slice()).unwrap();
}

/// Regression test for a bug where serializing a `Value::List`/`Value::Compound` field containing
/// a zero-length list wrote no header at all for it (not even a zero count), desyncing every
/// subsequent field. Reproduced via a `Cauldron` block-entity NBT tag, which - matching Java
/// Geyser's `CauldronBlock#createTag` - always includes an empty `Items` list
/// (`crates/geyserite-core/src/level/block/cauldron_block.rs`).
#[test]
fn read_write_empty_list_field() {
    let value = Value::Compound(HashMap::from([
        ("Items".to_owned(), Value::List(vec![])),
        ("after".to_owned(), Value::Int(42)),
    ]));
    let bytes = to_net_bytes(&value).unwrap();
    let mut slice = bytes.as_slice();
    let back: Value = from_net_bytes(&mut slice).unwrap();
    assert_eq!(back, value);
}

/// {a: value} the way Java writes it
fn tag_a(value: &[u8]) -> Vec<u8> {
    [&[10, 0, value[0], 1, b'a'], &value[1..], &[0]].concat()
}

#[test]
fn arrays_are_no_lists() {
    let int = Value::Int;
    for (value, bytes) in [
        (Value::ByteArray(vec![1, 255]), &[7, 4, 1, 255][..]),
        (Value::IntArray(vec![7, -1]), &[11, 4, 14, 1]),
        (Value::LongArray(vec![7]), &[12, 2, 14]),
        (Value::IntArray(vec![]), &[11, 0]),
        (Value::List(vec![int(7), int(8)]), &[9, 3, 4, 14, 16]),
        (Value::List(vec![]), &[9, 0, 0]),
        (Value::EmptyList(FieldType::Compound), &[9, 10, 0]),
        (Value::List(vec![Value::EmptyList(FieldType::Int), Value::List(vec![])]), &[9, 9, 4, 3, 0, 0, 0]),
        // The type of the arrays stands in front of the list
        (Value::List(vec![Value::IntArray(vec![7]), Value::IntArray(vec![])]), &[9, 11, 4, 2, 14, 0]),
    ] {
        let tag = Value::Compound(HashMap::from([("a".to_owned(), value)]));
        assert_eq!(to_net_bytes(&tag).unwrap(), tag_a(bytes));
        assert_eq!(from_net_bytes::<Value, _>(&mut tag_a(bytes).as_slice()).unwrap(), tag);
        for bytes in [to_le_bytes(&tag).unwrap(), to_be_bytes(&tag).unwrap()] {
            let read = from_le_bytes::<Value, _>(&mut bytes.as_slice())
                .or_else(|_| from_be_bytes(&mut bytes.as_slice()));
            assert_eq!(read.unwrap(), tag);
        }
    }
}

#[test]
fn arrays_are_sequences_for_other_types() {
    #[derive(Deserialize, Debug, PartialEq)]
    struct Data {
        a: Vec<i32>,
    }
    #[derive(Deserialize)]
    struct Nothing {}

    for bytes in [&[11, 4, 14, 16][..], &[9, 3, 4, 14, 16]] {
        let bytes = tag_a(bytes);
        assert_eq!(from_net_bytes::<Data, _>(&mut bytes.as_slice()).unwrap(), Data { a: vec![7, 8] });
        from_net_bytes::<Nothing, _>(&mut bytes.as_slice()).unwrap();
    }
}

#[test]
fn wrong_lengths_are_read_like_in_java() {
    let read = |bytes: &[u8]| from_net_bytes::<Value, _>(&mut tag_a(bytes).as_slice());
    let empty = Value::Compound(HashMap::from([("a".to_owned(), Value::List(vec![]))]));
    // A list with a negative length and one of end tags
    assert_eq!(read(&[9, 3, 1]).unwrap(), empty);
    assert_eq!(read(&[9, 0, 6]).unwrap(), empty);
    for array in [7, 11, 12] {
        assert!(read(&[array, 1]).is_err());
        // 2147483647 elements, but there is nothing
        assert!(read(&[array, 0xFE, 0xFF, 0xFF, 0xFF, 0x0F]).is_err());
    }
}

#[test]
fn nesting_ends_before_the_stack_does() {
    let nested = |depth: usize| {
        let mut bytes = [10, 0].repeat(depth);
        bytes.extend(vec![0; depth]);
        from_net_bytes::<Value, _>(&mut bytes.as_slice())
    };
    assert!(nested(512).is_ok());
    assert!(nested(513).is_err());
    assert!(nested(1_000_000).is_err());

    let lists = [&[10, 0, 9, 0][..], &[9, 2].repeat(1_000_000)].concat();
    assert!(from_net_bytes::<Value, _>(&mut lists.as_slice()).is_err());
}
