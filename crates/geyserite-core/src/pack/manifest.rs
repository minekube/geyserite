//! Resource pack manifest types
//!
//! Ported from: org/geysermc/geyser/api/pack/ResourcePackManifest.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/pack/ResourcePackManifest.java

use std::fmt;
use uuid::Uuid;

/// Resource pack manifest version
///
/// Ported from: org/geysermc/geyser/api/pack/ResourcePackManifest.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/pack/ResourcePackManifest.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ManifestVersion {
    /// Major version
    pub major: i32,
    /// Minor version
    pub minor: i32,
    /// Patch version
    pub patch: i32,
}

impl ManifestVersion {
    /// Create a new version
    pub fn new(major: i32, minor: i32, patch: i32) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }

    /// Parse from array [major, minor, patch]
    pub fn from_array(arr: &[i32]) -> Option<Self> {
        if arr.len() >= 3 {
            Some(Self::new(arr[0], arr[1], arr[2]))
        } else {
            None
        }
    }
}

impl fmt::Display for ManifestVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// Resource pack manifest header
#[derive(Debug, Clone)]
pub struct ManifestHeader {
    /// Pack UUID
    pub uuid: Uuid,
    /// Pack version
    pub version: ManifestVersion,
    /// Pack name
    pub name: String,
    /// Pack description
    pub description: String,
    /// Minimum supported Minecraft version
    pub min_engine_version: ManifestVersion,
}

impl ManifestHeader {
    /// Create a new header
    pub fn new(
        uuid: Uuid,
        version: ManifestVersion,
        name: impl Into<String>,
        description: impl Into<String>,
    ) -> Self {
        Self {
            uuid,
            version,
            name: name.into(),
            description: description.into(),
            min_engine_version: ManifestVersion::default(),
        }
    }
}

/// Resource pack manifest module
#[derive(Debug, Clone)]
pub struct ManifestModule {
    /// Module UUID
    pub uuid: Uuid,
    /// Module version
    pub version: ManifestVersion,
    /// Module type (e.g., "resources", "data")
    pub module_type: String,
    /// Module description
    pub description: String,
}

impl ManifestModule {
    /// Create a new module
    pub fn new(
        uuid: Uuid,
        version: ManifestVersion,
        module_type: impl Into<String>,
        description: impl Into<String>,
    ) -> Self {
        Self {
            uuid,
            version,
            module_type: module_type.into(),
            description: description.into(),
        }
    }
}

/// Resource pack dependency
#[derive(Debug, Clone)]
pub struct ManifestDependency {
    /// Dependency UUID
    pub uuid: Uuid,
    /// Dependency version
    pub version: ManifestVersion,
}

impl ManifestDependency {
    /// Create a new dependency
    pub fn new(uuid: Uuid, version: ManifestVersion) -> Self {
        Self { uuid, version }
    }
}

/// Resource pack subpack
#[derive(Debug, Clone)]
pub struct ManifestSubpack {
    /// Folder name where subpack is located
    pub folder_name: String,
    /// Subpack name
    pub name: String,
    /// Memory tier (each tier = 0.25 GB RAM)
    pub memory_tier: Option<f32>,
}

impl ManifestSubpack {
    /// Create a new subpack
    pub fn new(folder_name: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            folder_name: folder_name.into(),
            name: name.into(),
            memory_tier: None,
        }
    }

    /// Create with memory tier
    pub fn with_memory_tier(
        folder_name: impl Into<String>,
        name: impl Into<String>,
        memory_tier: f32,
    ) -> Self {
        Self {
            folder_name: folder_name.into(),
            name: name.into(),
            memory_tier: Some(memory_tier),
        }
    }
}

/// Resource pack setting (shown in client UI)
#[derive(Debug, Clone)]
pub struct ManifestSetting {
    /// Setting type (usually "label")
    pub setting_type: String,
    /// Setting text
    pub text: String,
}

impl ManifestSetting {
    /// Create a label setting
    pub fn label(text: impl Into<String>) -> Self {
        Self {
            setting_type: "label".to_string(),
            text: text.into(),
        }
    }
}

/// Resource pack manifest
///
/// Ported from: org/geysermc/geyser/api/pack/ResourcePackManifest.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/pack/ResourcePackManifest.java
#[derive(Debug, Clone)]
pub struct ResourcePackManifest {
    /// Format version (1 = skin packs, 2 = resource/behavior packs)
    pub format_version: i32,
    /// Manifest header
    pub header: ManifestHeader,
    /// Modules
    pub modules: Vec<ManifestModule>,
    /// Dependencies
    pub dependencies: Vec<ManifestDependency>,
    /// Subpacks
    pub subpacks: Vec<ManifestSubpack>,
    /// Settings
    pub settings: Vec<ManifestSetting>,
}

impl ResourcePackManifest {
    /// Create a new manifest
    pub fn new(header: ManifestHeader) -> Self {
        Self {
            format_version: 2,
            header,
            modules: Vec::new(),
            dependencies: Vec::new(),
            subpacks: Vec::new(),
            settings: Vec::new(),
        }
    }

    /// Add a module
    pub fn with_module(mut self, module: ManifestModule) -> Self {
        self.modules.push(module);
        self
    }

    /// Add a dependency
    pub fn with_dependency(mut self, dependency: ManifestDependency) -> Self {
        self.dependencies.push(dependency);
        self
    }

    /// Add a subpack
    pub fn with_subpack(mut self, subpack: ManifestSubpack) -> Self {
        self.subpacks.push(subpack);
        self
    }

    /// Add a setting
    pub fn with_setting(mut self, setting: ManifestSetting) -> Self {
        self.settings.push(setting);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_version() {
        let v = ManifestVersion::new(1, 2, 3);
        assert_eq!(v.to_string(), "1.2.3");
    }

    #[test]
    fn test_manifest() {
        let header = ManifestHeader::new(
            Uuid::new_v4(),
            ManifestVersion::new(1, 0, 0),
            "Test Pack",
            "A test resource pack",
        );

        let manifest = ResourcePackManifest::new(header)
            .with_setting(ManifestSetting::label("Test label"));

        assert_eq!(manifest.format_version, 2);
        assert_eq!(manifest.settings.len(), 1);
    }
}
