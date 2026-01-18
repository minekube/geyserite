//! NbtMap and NbtMapBuilder types
//!
//! Ported from: org/cloudburstmc/nbt/NbtMap.java
//! Ported from: org/cloudburstmc/nbt/NbtMapBuilder.java
//! Link: https://github.com/CloudburstMC/NBT

use std::collections::HashMap;
use crate::value::Value;

/// Immutable NBT compound tag (map of string keys to NBT values)
///
/// Ported from CloudburstMC's NbtMap.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NbtMap {
    map: HashMap<String, Value>,
}

impl NbtMap {
    /// Create an empty NbtMap
    pub fn new() -> Self {
        Self {
            map: HashMap::new(),
        }
    }

    /// Create an NbtMap from a HashMap
    pub fn from_map(map: HashMap<String, Value>) -> Self {
        Self { map }
    }

    /// Create a builder for constructing an NbtMap
    pub fn builder() -> NbtMapBuilder {
        NbtMapBuilder::new()
    }

    /// Get a value by key
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.map.get(key)
    }

    /// Check if the map contains a key
    pub fn contains_key(&self, key: &str) -> Option<&Value> {
        self.map.get(key)
    }

    /// Get the number of entries
    pub fn len(&self) -> usize {
        self.map.len()
    }

    /// Check if the map is empty
    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    /// Iterate over key-value pairs
    pub fn iter(&self) -> impl Iterator<Item = (&String, &Value)> {
        self.map.iter()
    }

    /// Get keys
    pub fn keys(&self) -> impl Iterator<Item = &String> {
        self.map.keys()
    }

    /// Get values
    pub fn values(&self) -> impl Iterator<Item = &Value> {
        self.map.values()
    }

    // Type-specific getters

    /// Get a byte value
    pub fn get_byte(&self, key: &str) -> Option<i8> {
        self.get(key).and_then(|v| v.as_byte().copied())
    }

    /// Get a short value
    pub fn get_short(&self, key: &str) -> Option<i16> {
        self.get(key).and_then(|v| v.as_short().copied())
    }

    /// Get an int value
    pub fn get_int(&self, key: &str) -> Option<i32> {
        self.get(key).and_then(|v| v.as_int().copied())
    }

    /// Get a long value
    pub fn get_long(&self, key: &str) -> Option<i64> {
        self.get(key).and_then(|v| v.as_long().copied())
    }

    /// Get a float value
    pub fn get_float(&self, key: &str) -> Option<f32> {
        self.get(key).and_then(|v| v.as_float().copied())
    }

    /// Get a double value
    pub fn get_double(&self, key: &str) -> Option<f64> {
        self.get(key).and_then(|v| v.as_double().copied())
    }

    /// Get a string value
    pub fn get_string(&self, key: &str) -> Option<&String> {
        self.get(key).and_then(|v| v.as_string())
    }

    /// Get a compound value (nested NbtMap)
    pub fn get_compound(&self, key: &str) -> Option<NbtMap> {
        self.get(key).and_then(|v| {
            v.as_compound().map(|map| NbtMap::from_map(map.clone()))
        })
    }

    /// Get a list value
    pub fn get_list(&self, key: &str) -> Option<&Vec<Value>> {
        self.get(key).and_then(|v| v.as_list())
    }

    /// Get a byte array
    pub fn get_byte_array(&self, key: &str) -> Option<&Vec<u8>> {
        self.get(key).and_then(|v| v.as_byte_array())
    }

    /// Get an int array
    pub fn get_int_array(&self, key: &str) -> Option<&Vec<i32>> {
        self.get(key).and_then(|v| v.as_int_array())
    }

    /// Get a long array
    pub fn get_long_array(&self, key: &str) -> Option<&Vec<i64>> {
        self.get(key).and_then(|v| v.as_long_array())
    }

    /// Convert to HashMap (consuming self)
    pub fn into_map(self) -> HashMap<String, Value> {
        self.map
    }

    /// Get reference to inner HashMap
    pub fn as_map(&self) -> &HashMap<String, Value> {
        &self.map
    }
}

/// Builder for constructing NbtMap instances
///
/// Ported from CloudburstMC's NbtMapBuilder.
#[derive(Debug, Clone, Default)]
pub struct NbtMapBuilder {
    map: HashMap<String, Value>,
}

impl NbtMapBuilder {
    /// Create a new builder
    pub fn new() -> Self {
        Self {
            map: HashMap::new(),
        }
    }

    /// Put a byte value
    pub fn put_byte(mut self, key: impl Into<String>, value: i8) -> Self {
        self.map.insert(key.into(), Value::Byte(value));
        self
    }

    /// Put a short value
    pub fn put_short(mut self, key: impl Into<String>, value: i16) -> Self {
        self.map.insert(key.into(), Value::Short(value));
        self
    }

    /// Put an int value
    pub fn put_int(mut self, key: impl Into<String>, value: i32) -> Self {
        self.map.insert(key.into(), Value::Int(value));
        self
    }

    /// Put a long value
    pub fn put_long(mut self, key: impl Into<String>, value: i64) -> Self {
        self.map.insert(key.into(), Value::Long(value));
        self
    }

    /// Put a float value
    pub fn put_float(mut self, key: impl Into<String>, value: f32) -> Self {
        self.map.insert(key.into(), Value::Float(value));
        self
    }

    /// Put a double value
    pub fn put_double(mut self, key: impl Into<String>, value: f64) -> Self {
        self.map.insert(key.into(), Value::Double(value));
        self
    }

    /// Put a string value
    pub fn put_string(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.map.insert(key.into(), Value::String(value.into()));
        self
    }

    /// Put a compound value (nested NbtMap)
    pub fn put_compound(mut self, key: impl Into<String>, value: NbtMap) -> Self {
        self.map.insert(key.into(), Value::Compound(value.into_map()));
        self
    }

    /// Put a list value
    pub fn put_list(mut self, key: impl Into<String>, value: Vec<Value>) -> Self {
        self.map.insert(key.into(), Value::List(value));
        self
    }

    /// Put a byte array
    pub fn put_byte_array(mut self, key: impl Into<String>, value: Vec<u8>) -> Self {
        self.map.insert(key.into(), Value::ByteArray(value));
        self
    }

    /// Put an int array
    pub fn put_int_array(mut self, key: impl Into<String>, value: Vec<i32>) -> Self {
        self.map.insert(key.into(), Value::IntArray(value));
        self
    }

    /// Put a long array
    pub fn put_long_array(mut self, key: impl Into<String>, value: Vec<i64>) -> Self {
        self.map.insert(key.into(), Value::LongArray(value));
        self
    }

    /// Put a raw Value
    pub fn put(mut self, key: impl Into<String>, value: Value) -> Self {
        self.map.insert(key.into(), value);
        self
    }

    /// Build the final NbtMap
    pub fn build(self) -> NbtMap {
        NbtMap::from_map(self.map)
    }
}

impl From<HashMap<String, Value>> for NbtMap {
    fn from(map: HashMap<String, Value>) -> Self {
        NbtMap::from_map(map)
    }
}

impl From<NbtMap> for HashMap<String, Value> {
    fn from(nbt_map: NbtMap) -> Self {
        nbt_map.into_map()
    }
}

impl From<Value> for NbtMap {
    fn from(value: Value) -> Self {
        match value {
            Value::Compound(map) => NbtMap::from_map(map),
            _ => NbtMap::new(), // Return empty map for non-compound values
        }
    }
}
