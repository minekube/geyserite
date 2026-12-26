//! What a server has sent about its registries, before it is read
//!
//! No Java counterpart: Java reads each registry for every player when it comes. Here it waits for all of
//! them, as players of the same server share what was read.

use geyserite_protocol_java::packets::clientbound::RegistryEntry;
use nbtx::Value;
use sha2::{Digest, Sha256};

/// Registries with their entries, in the order in which they came
#[derive(Debug, Default)]
pub struct Received(Vec<(String, Vec<RegistryEntry>)>);

/// Stands for the whole content. Nobody can find another content with the same one.
pub type Fingerprint = [u8; 32];

impl Received {
    /// A registry may come in several parts
    pub fn add(&mut self, registry: String, entries: Vec<RegistryEntry>) {
        match self.0.iter_mut().find(|(other, _)| *other == registry) {
            Some((_, all)) => all.extend(entries),
            None => self.0.push((registry, entries)),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn registries(&self) -> impl Iterator<Item = (&str, &[RegistryEntry])> {
        self.0.iter().map(|(registry, entries)| (registry.as_str(), entries.as_slice()))
    }

    pub fn fingerprint(&self) -> Fingerprint {
        let mut hash = Sha256::new();
        for (registry, entries) in &self.0 {
            add_text(&mut hash, registry);
            add_length(&mut hash, entries.len());
            for entry in entries {
                add_text(&mut hash, &entry.id);
                match &entry.data {
                    Some(data) => add_value(&mut hash, data),
                    None => hash.update([0]),
                }
            }
        }
        hash.finalize().into()
    }
}

fn add_length(hash: &mut Sha256, length: usize) {
    hash.update((length as u64).to_be_bytes());
}

/// With its length, so that two texts can't be mistaken for two others
fn add_text(hash: &mut Sha256, text: &str) {
    add_length(hash, text.len());
    hash.update(text);
}

fn add_value(hash: &mut Sha256, value: &Value) {
    hash.update([value.discriminant()]);
    match value {
        Value::Byte(value) => hash.update(value.to_be_bytes()),
        Value::Short(value) => hash.update(value.to_be_bytes()),
        Value::Int(value) => hash.update(value.to_be_bytes()),
        Value::Long(value) => hash.update(value.to_be_bytes()),
        Value::Float(value) => hash.update(value.to_be_bytes()),
        Value::Double(value) => hash.update(value.to_be_bytes()),
        Value::ByteArray(bytes) => {
            add_length(hash, bytes.len());
            hash.update(bytes);
        }
        Value::String(text) => add_text(hash, text),
        Value::List(values) => {
            add_length(hash, values.len());
            values.iter().for_each(|value| add_value(hash, value));
        }
        Value::EmptyList(_) => add_length(hash, 0),
        Value::Compound(compound) => {
            // They have no order of their own
            let mut entries: Vec<_> = compound.iter().collect();
            entries.sort_unstable_by_key(|(key, _)| *key);
            add_length(hash, entries.len());
            for (key, value) in entries {
                add_text(hash, key);
                add_value(hash, value);
            }
        }
        Value::IntArray(numbers) => {
            add_length(hash, numbers.len());
            numbers.iter().for_each(|number| hash.update(number.to_be_bytes()));
        }
        Value::LongArray(numbers) => {
            add_length(hash, numbers.len());
            numbers.iter().for_each(|number| hash.update(number.to_be_bytes()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn received(registry: &str, entries: &[(&str, Option<Value>)]) -> Received {
        let entry = |(id, data): &(&str, Option<Value>)| RegistryEntry { id: id.to_string(), data: data.clone() };
        let mut received = Received::default();
        received.add(registry.to_string(), entries.iter().map(entry).collect());
        received
    }

    fn compound(entries: &[(&str, Value)]) -> Option<Value> {
        Some(Value::Compound(entries.iter().map(|(key, value)| (key.to_string(), value.clone())).collect()))
    }

    #[test]
    fn the_order_of_a_compound_does_not_matter() {
        let entries: Vec<_> = (0..20).map(|index| (format!("key{index}"), Value::Int(index))).collect();
        // Every map has another order
        let one = received("a", &[("b", Some(Value::Compound(entries.iter().cloned().collect())))]);
        let other = received("a", &[("b", Some(Value::Compound(entries.iter().rev().cloned().collect())))]);
        assert_eq!(one.fingerprint(), other.fingerprint());
    }

    #[test]
    fn every_difference_is_noticed() {
        let value = |value| compound(&[("key", value)]);
        let all = [
            received("a", &[]),
            received("b", &[]),
            received("a", &[("b", None)]),
            received("a", &[("b", None), ("c", None)]),
            received("a", &[("c", None), ("b", None)]),
            received("a", &[("b", compound(&[]))]),
            received("a", &[("b", value(Value::Int(1)))]),
            received("a", &[("b", value(Value::Int(2)))]),
            received("a", &[("b", value(Value::Float(f32::from_bits(1))))]),
            received("a", &[("b", value(Value::IntArray(vec![1])))]),
            received("a", &[("b", value(Value::List(vec![Value::Int(1)])))]),
            received("a", &[("b", value(Value::List(vec![Value::List(vec![]), Value::Int(1)])))]),
            received("a", &[("b", value(Value::List(vec![Value::List(vec![Value::Int(1)])])))]),
            received("a", &[("b", value(Value::String("1".to_string())))]),
        ];
        for (index, one) in all.iter().enumerate() {
            for other in &all[index + 1..] {
                assert_ne!(one.fingerprint(), other.fingerprint(), "{one:?} and {other:?}");
            }
        }
    }

    #[test]
    fn a_registry_can_come_in_parts() {
        let mut parts = received("a", &[("b", None)]);
        parts.add("a".to_string(), vec![RegistryEntry { id: "c".to_string(), data: None }]);
        assert_eq!(parts.fingerprint(), received("a", &[("b", None), ("c", None)]).fingerprint());
    }
}
