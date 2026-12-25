//! Geyser resource pack manifest with JSON deserialization support
//!
//! Ported from: org/geysermc/geyser/pack/GeyserResourcePackManifest.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/pack/GeyserResourcePackManifest.java

use serde::{Deserialize, Deserializer};
use std::fmt;
use uuid::Uuid;
use geyserite_api::pack::{ResourcePackManifest, ResourcePackHeader};

/// Geyser resource pack manifest
///
/// This is the deserialization format for Bedrock resource pack manifest.json files. Any field can
/// be missing, for example most modules have no description.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct GeyserResourcePackManifest {
    /// Format version (1 = skin packs, 2 = resource/behavior packs)
    #[serde(rename = "format_version")]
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
    pub name: String,

    /// Pack description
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
    #[serde(rename = "type")]
    pub module_type: String,

    /// Module description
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
    #[serde(rename = "folder_name")]
    pub folder_name: String,

    /// Subpack name
    pub name: String,

    /// Memory tier (each tier = 0.25 GB RAM)
    #[serde(rename = "memory_tier")]
    pub memory_tier: Option<f32>,
}

/// Pack setting (shown in client UI)
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Setting {
    /// Setting type (usually "label")
    #[serde(rename = "type")]
    pub setting_type: String,

    /// Setting text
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

impl<'de> Deserialize<'de> for Version {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        use serde::de::{self, Visitor};

        struct VersionVisitor;

        impl<'de> Visitor<'de> for VersionVisitor {
            type Value = Version;

            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("a version array [major, minor, patch] or string \"major.minor.patch\"")
            }

            fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
            where
                A: de::SeqAccess<'de>,
            {
                let major = seq.next_element::<i32>()?.unwrap_or(0);
                let minor = seq.next_element::<i32>()?.unwrap_or(0);
                let patch = seq.next_element::<i32>()?.unwrap_or(0);
                Ok(Version::new(major, minor, patch))
            }

            fn visit_str<E>(self, v: &str) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                // Parse string format like "1.0.0" (upstream 95de51812)
                let parts: Vec<&str> = v.split('.').collect();
                let major = parts.first().and_then(|s| s.parse().ok()).unwrap_or(0);
                let minor = parts.get(1).and_then(|s| s.parse().ok()).unwrap_or(0);
                let patch = parts.get(2).and_then(|s| s.parse().ok()).unwrap_or(0);
                Ok(Version::new(major, minor, patch))
            }
        }

        deserializer.deserialize_any(VersionVisitor)
    }
}

/// Helper to ensure collections are never null (use empty vec instead)
fn ensure_non_null<'de, D, T>(deserializer: D) -> Result<Vec<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Ok(Option::<Vec<T>>::deserialize(deserializer)?.unwrap_or_default())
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

        let manifest: GeyserResourcePackManifest = serde_json::from_str(json).unwrap();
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

        let manifest: GeyserResourcePackManifest = serde_json::from_str(json).unwrap();
        assert_eq!(manifest.modules.len(), 0);
        assert_eq!(manifest.dependencies.len(), 0);
    }
}
