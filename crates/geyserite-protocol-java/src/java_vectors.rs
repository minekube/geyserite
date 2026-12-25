//! Compares the readers and writers with bytes that MCProtocolLib itself wrote
//!
//! `tools/java-wire-vectors` makes the file. Each line has a kind, an id, a name, the bytes
//! and for texts their JSON.

use bytes::{Bytes, BytesMut};
use serde_json::Value;

use crate::data::component::{read_data_component_patch, read_nbt, write_data_component_patch};
use crate::data::DataComponentType;
use crate::packets::clientbound::{read_component, write_component};

const VECTORS: &str = include_str!("../tests/data/java_26.4.1.txt");

struct Vector {
    kind: &'static str,
    id: i32,
    name: &'static str,
    bytes: Vec<u8>,
    json: &'static str,
}

fn vectors() -> impl Iterator<Item = Vector> {
    VECTORS.lines().map(|line| {
        let fields: Vec<_> = line.splitn(5, ' ').collect();
        let hex = fields[3].trim_start_matches('-');
        Vector {
            kind: fields[0],
            id: fields[1].parse().unwrap(),
            name: fields[2],
            bytes: (0..hex.len())
                .step_by(2)
                .map(|at| u8::from_str_radix(&hex[at..at + 2], 16).unwrap())
                .collect(),
            json: fields.get(4).copied().unwrap_or_default(),
        }
    })
}

/// Collects what is wrong, so one run shows all of it
#[track_caller]
fn check(vectors: impl Iterator<Item = Vector>, check: impl Fn(&Vector) -> Result<(), String>) {
    let mut count = 0;
    let mut errors = Vec::new();
    for vector in vectors {
        count += 1;
        if let Err(error) = check(&vector) {
            errors.push(format!("{} {} {}: {error}", vector.kind, vector.id, vector.name));
        }
    }
    assert!(count > 0);
    assert!(errors.is_empty(), "{} of {count} failed\n{}", errors.len(), errors.join("\n"));
}

/// Every prefix of the bytes must be refused, and all of them give the same bytes again
fn same_bytes(
    bytes: &[u8],
    again: impl Fn(&mut Bytes) -> Result<BytesMut, String>,
) -> Result<(), String> {
    for end in 0..bytes.len() {
        if again(&mut Bytes::copy_from_slice(&bytes[..end])).is_ok() {
            return Err(format!("readable with {end} of {} bytes", bytes.len()));
        }
    }
    let mut buf = Bytes::copy_from_slice(bytes);
    let written = again(&mut buf)?;
    if !buf.is_empty() {
        return Err(format!("{} of {} bytes are left", buf.len(), bytes.len()));
    }
    if written != bytes {
        return Err(format!("\n  read    {bytes:02x?}\n  written {:02x?}", &written[..]));
    }
    Ok(())
}

#[test]
fn components() {
    let last = vectors().filter(|vector| vector.kind == "component").last().unwrap();
    assert_eq!(last.id as usize, DataComponentType::VALUES.len() - 1);
    check(vectors().filter(|vector| vector.kind == "component"), |vector| {
        let component = DataComponentType::from_id(vector.id).ok_or("unknown")?;
        if DataComponentType::from_key(vector.name) != Some(component) {
            return Err(format!("{component:?} has another key"));
        }
        let patch = [&[1, 0, vector.id as u8], vector.bytes.as_slice()].concat();
        same_bytes(&patch, |buf| {
            let patch = read_data_component_patch(buf).map_err(|error| error.to_string())?;
            let mut written = BytesMut::new();
            write_data_component_patch(&mut written, &patch, false);
            Ok(written)
        })
    });
}

fn parse(json: &str) -> Value {
    serde_json::from_str(json).unwrap()
}

/// Gson writes values out that mean the same as nothing, and has other forms of ids and heads
fn without_defaults(json: Value) -> Value {
    match json {
        Value::Array(list) => list.into_iter().map(without_defaults).collect(),
        Value::Object(map) => map
            .into_iter()
            .filter(|(key, value)| match key.as_str() {
                "interpret" | "plain" => *value != Value::Bool(false),
                "hat" => *value != Value::Bool(true),
                "count" => *value != Value::from(1),
                _ => true,
            })
            .map(|(key, value)| {
                let value = match (key.as_str(), value) {
                    ("player", name @ Value::String(_)) => serde_json::json!({ "name": name }),
                    ("uuid", Value::Array(ints)) => {
                        let bytes = ints.iter().flat_map(|int| {
                            i32::try_from(int.as_i64().unwrap()).unwrap().to_be_bytes()
                        });
                        let bytes: Vec<u8> = bytes.collect();
                        uuid::Uuid::from_slice(&bytes).unwrap().to_string().into()
                    }
                    (_, value) => without_defaults(value),
                };
                (key, value)
            })
            .collect(),
        value => value,
    }
}

/// The tag of a text component, then the JSON that Gson writes for it
#[test]
fn text_components() {
    check(vectors().filter(|vector| vector.kind == "text"), |vector| {
        let mut buf = Bytes::copy_from_slice(&vector.bytes);
        let json = read_component(&mut buf).map_err(|error| error.to_string())?;
        if !buf.is_empty() {
            return Err(format!("{} bytes are left", buf.len()));
        }
        if parse(&json) != without_defaults(parse(vector.json)) {
            return Err(format!("\n  Java {}\n  Rust {json}", vector.json));
        }
        // The same tag again, whose keys may have another order
        let mut written = BytesMut::new();
        write_component(&mut written, &json);
        let tag = |bytes: &[u8]| read_nbt(&mut Bytes::copy_from_slice(bytes)).unwrap();
        if tag(&written) != tag(&vector.bytes) {
            return Err(format!("\n  Java {:?}\n  Rust {:?}", tag(&vector.bytes), tag(&written)));
        }
        Ok(())
    });
}
