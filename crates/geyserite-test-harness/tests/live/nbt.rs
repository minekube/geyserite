use std::collections::{BTreeMap, HashMap};

use nbtx::Value;

/// NBT as commands write it, in the order of the alphabet and without the position
pub fn describe(tag: &HashMap<String, Value>) -> String {
    let entries: BTreeMap<_, _> = tag.iter().filter(|(key, _)| !["x", "y", "z"].contains(&key.as_str())).collect();
    let entries: Vec<_> = entries.into_iter().map(|(key, value)| format!("{key}:{}", describe_value(value))).collect();
    format!("{{{}}}", entries.join(","))
}

fn describe_value(value: &Value) -> String {
    match value {
        Value::Byte(value) => format!("{value}b"),
        Value::Short(value) => format!("{value}s"),
        Value::Int(value) => value.to_string(),
        Value::Long(value) => format!("{value}L"),
        Value::Float(value) => format!("{value}f"),
        Value::Double(value) => format!("{value}d"),
        Value::String(value) => format!("{value:?}"),
        Value::ByteArray(value) => format!("{value:?}b"),
        Value::IntArray(value) => format!("{value:?}i"),
        Value::LongArray(value) => format!("{value:?}L"),
        Value::List(values) => format!("[{}]", values.iter().map(describe_value).collect::<Vec<_>>().join(",")),
        Value::EmptyList(_) => "[]".to_owned(),
        Value::Compound(value) => describe(value),
    }
}
