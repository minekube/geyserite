//! Geyser resource pack manifest with JSON deserialization support
//!
//! Ported from: org/geysermc/geyser/pack/GeyserResourcePackManifest.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/pack/GeyserResourcePackManifest.java

use serde::de::Error;
use serde::{Deserialize, Deserializer};
use serde_json::Value;
use std::fmt;
use uuid::Uuid;
use geyserite_api::pack::{ResourcePackManifest, ResourcePackHeader};

/// Geyser resource pack manifest
///
/// This is the deserialization format for Bedrock resource pack manifest.json files. Any field can
/// be missing, for example most modules have no description. [`Self::parse`] reads what people
/// write by hand.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct GeyserResourcePackManifest {
    /// Format version (1 = skin packs, 2 = resource/behavior packs)
    #[serde(rename = "format_version", deserialize_with = "whole_number")]
    pub format_version: i32,

    /// Manifest header
    pub header: Header,

    /// Modules (resources, data, etc.)
    #[serde(default, deserialize_with = "ensure_non_null")]
    pub modules: Vec<Module>,

    /// Dependencies on other packs
    #[serde(default, deserialize_with = "ensure_non_null")]
    pub dependencies: Vec<Dependency>,

    /// Subpacks (variants of the pack for different devices)
    #[serde(default, deserialize_with = "ensure_non_null")]
    pub subpacks: Vec<Subpack>,

    /// Settings (shown in client UI)
    #[serde(default, deserialize_with = "ensure_non_null")]
    pub settings: Vec<Setting>,
}

/// Manifest header section
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Header {
    /// Pack UUID
    pub uuid: Uuid,

    /// Pack version
    pub version: Version,

    /// Pack name
    #[serde(deserialize_with = "text")]
    pub name: String,

    /// Pack description
    #[serde(deserialize_with = "text")]
    pub description: String,

    /// Minimum supported Minecraft version
    #[serde(rename = "min_engine_version")]
    pub minimum_supported_minecraft_version: Version,

    /// Cached API version (computed from version field)
    #[serde(skip)]
    pub api_version: std::sync::OnceLock<geyserite_api::pack::ResourcePackManifestVersion>,
}

/// Manifest module section
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Module {
    /// Module UUID
    pub uuid: Uuid,

    /// Module version
    pub version: Version,

    /// Module type (e.g., "resources", "data")
    #[serde(rename = "type", deserialize_with = "text")]
    pub module_type: String,

    /// Module description
    #[serde(deserialize_with = "text")]
    pub description: String,
}

/// Pack dependency
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Dependency {
    /// Dependency UUID
    pub uuid: Uuid,

    /// Dependency version
    pub version: Version,
}

/// Pack subpack (variant for different devices/memory tiers)
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Subpack {
    /// Folder name where subpack is located
    #[serde(deserialize_with = "text")]
    pub folder_name: String,

    /// Subpack name
    #[serde(deserialize_with = "text")]
    pub name: String,

    /// Memory tier (each tier = 0.25 GB RAM)
    #[serde(deserialize_with = "memory_tier")]
    pub memory_tier: Option<f32>,
}

/// Pack setting (shown in client UI)
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Setting {
    /// Setting type (usually "label")
    #[serde(rename = "type", deserialize_with = "text")]
    pub setting_type: String,

    /// Setting text
    #[serde(deserialize_with = "text")]
    pub text: String,
}

/// Version in manifest (stored as [major, minor, patch] array in JSON)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Version {
    /// Major version
    pub major: i32,
    /// Minor version
    pub minor: i32,
    /// Patch version
    pub patch: i32,
}

impl Version {
    /// Like in Java there is none for a number that isn't one, like in `1.0.0-beta`. The pack would
    /// be offered with another version than the client finds in it.
    ///
    /// Ported from: `VersionDeserializer.deserialize`
    fn from_json(json: &Value) -> Option<Self> {
        let text = match json {
            Value::Array(numbers) => {
                let number = |index| match numbers.get(index)? {
                    Value::Number(number) => number.as_i64().or(number.as_f64().map(|it| it as i64)).map(|it| it as i32),
                    Value::String(text) => text.parse().ok(),
                    _ => None,
                };
                return Some(Self::new(number(0)?, number(1)?, number(2)?));
            }
            Value::String(text) => text.clone(),
            Value::Number(number) => number.to_string(),
            _ => return None,
        };
        let mut parts = text.trim_end_matches('.').split('.');
        let mut number = || parts.next().map_or(Some(0), |part| part.parse().ok());
        Some(Self::new(number()?, number()?, number()?))
    }

    /// Create a new version
    pub fn new(major: i32, minor: i32, patch: i32) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

impl GeyserResourcePackManifest {
    /// Takes the mistakes that Gson takes in Java.
    pub fn parse(json: &str) -> Result<Self, serde_json::Error> {
        let mut manifest: Value = serde_json::from_str(&strict_json(json))?;
        remove_nulls(&mut manifest);
        Self::deserialize(manifest)
    }
}

/// Removes comments, escapes line breaks in texts and writes `null` where a list misses an element, as
/// after its last comma.
fn strict_json(json: &str) -> String {
    let mut result = String::with_capacity(json.len());
    let mut rest = json.trim_start_matches('\u{feff}').chars().peekable();
    let mut in_string = false;
    while let Some(c) = rest.next() {
        match (in_string, c, rest.peek()) {
            (true, '\\', _) => {
                result.push(c);
                result.extend(rest.next());
                continue;
            }
            (true, '\0'..='\x1f', _) => {
                result.push_str(&format!("\\u{:04x}", u32::from(c)));
                continue;
            }
            (_, '"', _) => in_string = !in_string,
            (false, '#', _) | (false, '/', Some('/')) => {
                while rest.next_if(|&c| c != '\n').is_some() {}
                continue;
            }
            (false, '/', Some('*')) => {
                rest.next();
                while let Some(c) = rest.next() {
                    if c == '*' && rest.next_if_eq(&'/').is_some() {
                        break;
                    }
                }
                continue;
            }
            (false, ',' | ']', _) => {
                let before = result.trim_end();
                if before.ends_with(',') || c == ',' && before.ends_with('[') {
                    result.push_str("null");
                }
            }
            _ => {}
        }
        result.push(c);
    }
    result
}

/// What is `null` is as if it was missing.
fn remove_nulls(value: &mut Value) {
    match value {
        Value::Object(fields) => {
            fields.retain(|_, value| !value.is_null());
            fields.values_mut().for_each(remove_nulls);
        }
        Value::Array(elements) => elements.iter_mut().for_each(remove_nulls),
        _ => {}
    }
}

/// A number may be written as a text.
fn as_number(value: &Value) -> Option<f64> {
    value.as_f64().or_else(|| value.as_str()?.trim().parse().ok())
}

/// `2.0` is whole too.
fn as_whole_number(value: &Value) -> Option<i32> {
    as_number(value).filter(|&number| f64::from(number as i32) == number).map(|number| number as i32)
}

fn whole_number<'de, D: Deserializer<'de>>(deserializer: D) -> Result<i32, D::Error> {
    let value = Value::deserialize(deserializer)?;
    as_whole_number(&value).ok_or_else(|| D::Error::custom(format!("{value} is not a whole number")))
}

fn memory_tier<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<f32>, D::Error> {
    let value = Value::deserialize(deserializer)?;
    let tier = as_number(&value).ok_or_else(|| D::Error::custom(format!("{value} is not a number")))?;
    Ok(Some(tier as f32))
}

/// A text may be written as a number.
fn text<'de, D: Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
    match Value::deserialize(deserializer)? {
        Value::String(text) => Ok(text),
        value @ (Value::Number(_) | Value::Bool(_)) => Ok(value.to_string()),
        value => Err(D::Error::custom(format!("{value} is not a text"))),
    }
}

impl<'de> Deserialize<'de> for Version {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let json = Value::deserialize(deserializer)?;
        Version::from_json(&json).ok_or_else(|| D::Error::custom(format!("Unsure how to convert {json} to version")))
    }
}

/// Neither a list nor its elements have to be there.
fn ensure_non_null<'de, D, T>(deserializer: D) -> Result<Vec<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    let elements = Option::<Vec<Option<T>>>::deserialize(deserializer)?.unwrap_or_default();
    Ok(elements.into_iter().flatten().collect())
}

// Implement ResourcePackHeader for Header
impl ResourcePackHeader for Header {
    fn uuid(&self) -> Uuid {
        self.uuid
    }

    fn version(&self) -> &geyserite_api::pack::ResourcePackManifestVersion {
        self.api_version.get_or_init(|| {
            geyserite_api::pack::ResourcePackManifestVersion::new(
                self.version.major as u32,
                self.version.minor as u32,
                self.version.patch as u32,
            )
        })
    }
}

// Implement ResourcePackManifest for GeyserResourcePackManifest
impl ResourcePackManifest for GeyserResourcePackManifest {
    fn header(&self) -> &dyn ResourcePackHeader {
        &self.header
    }

    fn has_subpack(&self, name: &str) -> bool {
        self.subpacks.iter().any(|s| s.name == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_version_display() {
        let v = Version::new(1, 2, 3);
        assert_eq!(v.to_string(), "1.2.3");
    }

    #[test]
    fn test_version_deserialize_array() {
        let json = "[1, 2, 3]";
        let v: Version = serde_json::from_str(json).unwrap();
        assert_eq!(v.major, 1);
        assert_eq!(v.minor, 2);
        assert_eq!(v.patch, 3);
    }

    #[test]
    fn versions_need_numbers() {
        let read = |json: &str| serde_json::from_str::<Version>(json).ok().map(|it| it.to_string());
        for (json, version) in [
            ("[1, 2, 3]", "1.2.3"), ("[1, 2, 3, 4]", "1.2.3"), (r#"["1", 2.7, 3]"#, "1.2.3"),
            (r#""1.2.3.x""#, "1.2.3"), (r#""1.2""#, "1.2.0"), (r#""1.2.""#, "1.2.0"), ("1.2", "1.2.0"),
        ] {
            assert_eq!(read(json).as_deref(), Some(version), "{json}");
        }
        for json in [r#""1.0.0-beta""#, "[1, 0]", r#""""#, r#""1..2""#, "true", "null", "{}", r#"["x", 0, 0]"#] {
            assert_eq!(read(json), None, "{json}");
        }
    }

    #[test]
    fn test_version_deserialize_string() {
        // Test string format (upstream 95de51812)
        let json = r#""1.2.3""#;
        let v: Version = serde_json::from_str(json).unwrap();
        assert_eq!(v.major, 1);
        assert_eq!(v.minor, 2);
        assert_eq!(v.patch, 3);

        // Test partial string
        let json = r#""1.2""#;
        let v: Version = serde_json::from_str(json).unwrap();
        assert_eq!(v.major, 1);
        assert_eq!(v.minor, 2);
        assert_eq!(v.patch, 0);
    }

    #[test]
    fn test_manifest_deserialize() {
        let json = r#"{
            "format_version": 2,
            "header": {
                "uuid": "550e8400-e29b-41d4-a716-446655440000",
                "version": [1, 0, 0],
                "name": "Test Pack",
                "description": "A test resource pack",
                "min_engine_version": [1, 19, 0]
            },
            "modules": [
                {
                    "uuid": "550e8400-e29b-41d4-a716-446655440001",
                    "version": [1, 0, 0],
                    "type": "resources"
                }
            ]
        }"#;

        let manifest: GeyserResourcePackManifest = GeyserResourcePackManifest::parse(json).unwrap();
        assert_eq!(manifest.format_version, 2);
        assert_eq!(manifest.header.name, "Test Pack");
        assert_eq!(manifest.modules.len(), 1);
        assert_eq!(manifest.dependencies.len(), 0); // Should be empty vec, not null
    }

    #[test]
    fn test_manifest_with_null_collections() {
        let json = r#"{
            "format_version": 2,
            "header": {
                "uuid": "550e8400-e29b-41d4-a716-446655440000",
                "version": [1, 0, 0],
                "name": "Test Pack",
                "description": "A test resource pack",
                "min_engine_version": [1, 19, 0]
            },
            "modules": null,
            "dependencies": null
        }"#;

        let manifest: GeyserResourcePackManifest = GeyserResourcePackManifest::parse(json).unwrap();
        assert_eq!(manifest.modules.len(), 0);
        assert_eq!(manifest.dependencies.len(), 0);
    }
}
