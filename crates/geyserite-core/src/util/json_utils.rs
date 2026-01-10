//! JSON utilities for parsing and serializing JSON data
//!
//! Ported from: org/geysermc/geyser/util/JsonUtils.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/JsonUtils.java

use serde::de::DeserializeOwned;
use serde_json::Value;
use std::io::Read;

/// Parse JSON from UTF-8 bytes into a type
///
/// # Arguments
/// * `bytes` - The UTF-8 encoded JSON bytes
///
/// # Errors
/// Returns an error if the JSON is invalid or cannot be deserialized into the target type
pub fn from_bytes<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, serde_json::Error> {
    let s = std::str::from_utf8(bytes)
        .map_err(|e| serde_json::Error::io(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!("Invalid UTF-8: {}", e)
        )))?;
    serde_json::from_str(s)
}

/// Parse JSON from a stream into a JSON object
///
/// # Arguments
/// * `stream` - The input stream containing JSON data
///
/// # Errors
/// Returns an error if the JSON is invalid or the stream cannot be read
pub fn from_stream(mut stream: impl Read) -> Result<Value, serde_json::Error> {
    serde_json::from_reader(&mut stream)
}

/// Parse JSON from a string into a JSON object
///
/// # Arguments
/// * `s` - The JSON string
///
/// # Errors
/// Returns an error if the JSON is invalid or is not an object
pub fn parse_json(s: &str) -> Result<Value, serde_json::Error> {
    let value: Value = serde_json::from_str(s)?;
    if value.is_object() {
        Ok(value)
    } else {
        Err(serde_json::Error::io(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!("Invalid JSON: not an object: {}", s)
        )))
    }
}

/// Parse JSON from a stream into a specific type
///
/// # Arguments
/// * `stream` - The input stream containing JSON data
///
/// # Errors
/// Returns an error if the JSON is invalid, the stream cannot be read, or
/// the JSON cannot be deserialized into the target type
pub fn from_stream_typed<T: DeserializeOwned>(mut stream: impl Read) -> Result<T, serde_json::Error> {
    serde_json::from_reader(&mut stream)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::{Deserialize, Serialize};

    #[derive(Debug, Serialize, Deserialize, PartialEq)]
    struct TestData {
        name: String,
        value: i32,
    }

    #[test]
    fn test_from_bytes() {
        let json = br#"{"name":"test","value":42}"#;
        let result: TestData = from_bytes(json).unwrap();
        assert_eq!(result.name, "test");
        assert_eq!(result.value, 42);
    }

    #[test]
    fn test_parse_json() {
        let json = r#"{"key":"value"}"#;
        let result = parse_json(json).unwrap();
        assert_eq!(result["key"], "value");
    }

    #[test]
    fn test_parse_json_not_object() {
        let json = r#"["array"]"#;
        let result = parse_json(json);
        assert!(result.is_err());
    }

    #[test]
    fn test_from_stream() {
        let json = br#"{"test":true}"#;
        let cursor = std::io::Cursor::new(json);
        let result = from_stream(cursor).unwrap();
        assert_eq!(result["test"], true);
    }

    #[test]
    fn test_from_stream_typed() {
        let json = br#"{"name":"typed","value":100}"#;
        let cursor = std::io::Cursor::new(json);
        let result: TestData = from_stream_typed(cursor).unwrap();
        assert_eq!(result, TestData {
            name: "typed".to_string(),
            value: 100,
        });
    }
}
