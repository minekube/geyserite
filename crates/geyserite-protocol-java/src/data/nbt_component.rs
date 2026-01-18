//! NBT Component Serializer
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/codec/NbtComponentSerializer.java
//! Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/codec/NbtComponentSerializer.java
//!
//! Converts between JSON text components and NBT format.
//! Adapted from ViaVersion's ComponentConverter.

use nbtx::Value as NbtValue;
use std::collections::HashMap;
use uuid::Uuid;

/// Keys that represent boolean values in NBT (stored as byte)
const BOOLEAN_TYPES: &[&str] = &[
    "interpret",
    "bold",
    "italic",
    "underlined",
    "strikethrough",
    "obfuscated",
];

/// Component type mappings (order matters)
const COMPONENT_TYPES: &[(&str, &str)] = &[
    ("text", "text"),
    ("translatable", "translate"),
    ("score", "score"),
    ("selector", "selector"),
    ("keybind", "keybind"),
    ("nbt", "nbt"),
];

/// Utility for converting between JSON text components and NBT format
pub struct NbtComponentSerializer;

impl NbtComponentSerializer {
    /// Convert an NBT tag to JSON string
    ///
    /// # Arguments
    /// * `tag` - The NBT value to convert
    ///
    /// # Returns
    /// JSON string representation of the component
    pub fn tag_component_to_json(tag: &NbtValue) -> String {
        Self::convert_to_json(None, tag)
    }

    /// Convert NBT to JSON string
    fn convert_to_json(key: Option<&str>, tag: &NbtValue) -> String {
        use std::fmt::Write;

        match tag {
            NbtValue::Compound(map) => {
                let mut result = String::from("{");
                let mut first = true;
                for (k, v) in map {
                    if !first {
                        result.push(',');
                    }
                    first = false;
                    let converted = Self::convert_to_json(Some(k), v);
                    write!(result, "\"{}\":{}", Self::escape_json(k), converted).unwrap();
                }
                result.push('}');
                result
            }
            NbtValue::List(list) => {
                let mut result = String::from("[");
                let mut first = true;
                for item in list {
                    if !first {
                        result.push(',');
                    }
                    first = false;
                    result.push_str(&Self::convert_to_json(None, item));
                }
                result.push(']');
                result
            }
            NbtValue::String(s) => format!("\"{}\"", Self::escape_json(s)),
            NbtValue::Byte(b) => {
                // Check if this is a boolean field
                if let Some(k) = key {
                    if BOOLEAN_TYPES.contains(&k) {
                        return if *b != 0 { "true" } else { "false" }.to_string();
                    }
                }
                b.to_string()
            }
            NbtValue::Short(s) => s.to_string(),
            NbtValue::Int(i) => i.to_string(),
            NbtValue::Long(l) => l.to_string(),
            NbtValue::Float(f) => f.to_string(),
            NbtValue::Double(d) => d.to_string(),
            NbtValue::ByteArray(arr) => {
                let values: Vec<String> = arr.iter().map(|b| b.to_string()).collect();
                format!("[{}]", values.join(","))
            }
            NbtValue::IntArray(arr) => {
                let values: Vec<String> = arr.iter().map(|i| i.to_string()).collect();
                format!("[{}]", values.join(","))
            }
            NbtValue::LongArray(arr) => {
                let values: Vec<String> = arr.iter().map(|l| l.to_string()).collect();
                format!("[{}]", values.join(","))
            }
        }
    }

    /// Escape special characters in JSON strings
    fn escape_json(s: &str) -> String {
        let mut result = String::with_capacity(s.len());
        for c in s.chars() {
            match c {
                '"' => result.push_str("\\\""),
                '\\' => result.push_str("\\\\"),
                '\n' => result.push_str("\\n"),
                '\r' => result.push_str("\\r"),
                '\t' => result.push_str("\\t"),
                _ => result.push(c),
            }
        }
        result
    }

    /// Convert int array to UUID
    pub fn from_int_array(parts: &[i32]) -> Option<Uuid> {
        if parts.len() != 4 {
            return Some(Uuid::nil());
        }
        let msb = ((parts[0] as u64) << 32) | (parts[1] as u32 as u64);
        let lsb = ((parts[2] as u64) << 32) | (parts[3] as u32 as u64);
        Some(Uuid::from_u64_pair(msb, lsb))
    }

    /// Convert UUID to int array parts
    pub fn to_int_array(uuid: Uuid) -> [i32; 4] {
        let msb = uuid.as_u128() >> 64;
        let lsb = uuid.as_u128() & 0xFFFF_FFFF_FFFF_FFFF;
        [
            (msb >> 32) as i32,
            msb as i32,
            (lsb >> 32) as i32,
            lsb as i32,
        ]
    }

    /// Convert UUID MSB/LSB to int array
    pub fn to_int_array_parts(msb: u64, lsb: u64) -> [i32; 4] {
        [
            (msb >> 32) as i32,
            msb as i32,
            (lsb >> 32) as i32,
            lsb as i32,
        ]
    }

    /// Parse a UUID string
    pub fn parse_uuid(uuid_string: &str) -> Option<Uuid> {
        Uuid::parse_str(uuid_string).ok()
    }

    /// Create a simple text component NBT
    pub fn text_component(text: &str) -> NbtValue {
        let mut map = HashMap::new();
        map.insert("type".to_string(), NbtValue::String("text".to_string()));
        map.insert("text".to_string(), NbtValue::String(text.to_string()));
        NbtValue::Compound(map)
    }

    /// Get component type from NBT map
    pub fn get_component_type(nbt: &NbtValue) -> Option<&str> {
        if let NbtValue::Compound(map) = nbt {
            if let Some(NbtValue::String(t)) = map.get("type") {
                return Some(t);
            }
            // Try to infer type from fields
            for (type_key, field_key) in COMPONENT_TYPES {
                if map.contains_key(*field_key) {
                    return Some(*type_key);
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_uuid_to_int_array() {
        let uuid = Uuid::parse_str("f47ac10b-58cc-4372-a567-0e02b2c3d479").unwrap();
        let arr = NbtComponentSerializer::to_int_array(uuid);
        let back = NbtComponentSerializer::from_int_array(&arr).unwrap();
        assert_eq!(uuid, back);
    }

    #[test]
    fn test_text_component() {
        let nbt = NbtComponentSerializer::text_component("Hello");
        let json = NbtComponentSerializer::tag_component_to_json(&nbt);
        assert!(json.contains("\"text\":\"Hello\""));
    }

    #[test]
    fn test_escape_json() {
        let escaped = NbtComponentSerializer::escape_json("Hello\n\"World\"");
        assert_eq!(escaped, "Hello\\n\\\"World\\\"");
    }

    #[test]
    fn test_get_component_type() {
        let nbt = NbtComponentSerializer::text_component("Hello");
        assert_eq!(NbtComponentSerializer::get_component_type(&nbt), Some("text"));
    }
}
