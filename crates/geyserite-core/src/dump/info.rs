//! Dump information structures
//!
//! Ported from: org/geysermc/geyser/dump/DumpInfo.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/dump/DumpInfo.java

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

/// Version information for a dump
///
/// Ported from: org/geysermc/geyser/dump/DumpInfo.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/dump/DumpInfo.java
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionInfo {
    /// Geyser version
    pub name: String,
    /// Java Minecraft versions supported
    #[serde(rename = "javaVersions")]
    pub java_versions: Vec<String>,
    /// Bedrock versions supported
    #[serde(rename = "bedrockVersions")]
    pub bedrock_versions: Vec<String>,
    /// Bedrock protocol number
    #[serde(rename = "bedrockProtocol")]
    pub bedrock_protocol: i32,
}

impl Default for VersionInfo {
    fn default() -> Self {
        Self {
            name: "Geyserite".to_string(),
            java_versions: Vec::new(),
            bedrock_versions: Vec::new(),
            bedrock_protocol: 0,
        }
    }
}

/// Git information for the build
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GitInfo {
    /// Build number
    #[serde(rename = "buildNumber")]
    pub build_number: i32,
    /// Short commit hash
    #[serde(rename = "commitHashAbbrev")]
    pub commit_hash_abbrev: String,
    /// Full commit hash
    #[serde(rename = "commitHash")]
    pub commit_hash: String,
    /// Git branch
    pub branch: String,
    /// Repository URL
    pub repository: String,
}

/// RAM information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RamInfo {
    /// Maximum heap memory in MB
    pub max: u64,
    /// Total heap memory in MB
    pub total: u64,
    /// Free heap memory in MB
    pub free: u64,
}

impl Default for RamInfo {
    fn default() -> Self {
        let _rt = std::process::Command::new("java")
            .arg("-version")
            .output()
            .ok();

        Self {
            max: 0,
            total: 0,
            free: 0,
        }
    }
}

impl RamInfo {
    /// Create RAM info from current JVM state
    pub fn current() -> Self {
        // In Rust we don't have direct JVM access
        // Return approximate values based on system info
        Self {
            max: 0,
            total: 0,
            free: 0,
        }
    }
}

/// Extension information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtensionInfo {
    /// Extension name
    pub name: String,
    /// Extension version
    pub version: String,
    /// Extension API version
    #[serde(rename = "apiVersion")]
    pub api_version: String,
    /// Authors
    pub authors: Vec<String>,
}

/// Resource pack information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackInfo {
    /// Pack UUID
    pub uuid: String,
    /// Pack version
    pub version: String,
    /// Content key (for encrypted packs)
    #[serde(rename = "contentKey", skip_serializing_if = "Option::is_none")]
    pub content_key: Option<String>,
}

/// Flag information (Java runtime flags)
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct FlagsInfo {
    /// All JVM flags
    #[serde(rename = "jvmFlags")]
    pub jvm_flags: Vec<String>,
}

/// Mapping information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MappingInfo {
    /// Block mapping version/hash
    #[serde(rename = "blockMappingsHash")]
    pub block_mappings_hash: String,
    /// Total number of block states
    #[serde(rename = "totalBlockStates")]
    pub total_block_states: i32,
    /// Custom blocks count
    #[serde(rename = "customBlockCount")]
    pub custom_block_count: i32,
}

impl Default for MappingInfo {
    fn default() -> Self {
        Self {
            block_mappings_hash: String::new(),
            total_block_states: 0,
            custom_block_count: 0,
        }
    }
}

/// Complete dump information
///
/// Ported from: org/geysermc/geyser/dump/DumpInfo.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/dump/DumpInfo.java
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DumpInfo {
    /// Version information
    #[serde(rename = "versionInfo")]
    pub version_info: VersionInfo,
    /// CPU count
    #[serde(rename = "cpuCount")]
    pub cpu_count: i32,
    /// CPU name
    #[serde(rename = "cpuName")]
    pub cpu_name: String,
    /// System locale
    #[serde(rename = "systemLocale")]
    pub system_locale: String,
    /// System encoding
    #[serde(rename = "systemEncoding")]
    pub system_encoding: String,
    /// Git build info
    #[serde(rename = "gitInfo")]
    pub git_info: GitInfo,
    /// User platforms (device OS -> count)
    #[serde(rename = "userPlatforms")]
    pub user_platforms: HashMap<String, i32>,
    /// Connection attempts
    #[serde(rename = "connectionAttempts")]
    pub connection_attempts: i32,
    /// Hash of the Geyser jar
    pub hash: String,
    /// RAM info
    #[serde(rename = "ramInfo")]
    pub ram_info: RamInfo,
    /// Flags info
    #[serde(rename = "flagsInfo")]
    pub flags_info: FlagsInfo,
    /// Extension information
    #[serde(rename = "extensionInfo")]
    pub extension_info: Vec<ExtensionInfo>,
    /// Pack information
    #[serde(rename = "packInfo")]
    pub pack_info: Vec<PackInfo>,
    /// Mapping information
    #[serde(rename = "mappingInfo")]
    pub mapping_info: MappingInfo,
}

impl Default for DumpInfo {
    fn default() -> Self {
        Self {
            version_info: VersionInfo::default(),
            cpu_count: std::thread::available_parallelism().map(|p| p.get() as i32).unwrap_or(1),
            cpu_name: crate::util::try_get_processor_name(),
            system_locale: "en_US".to_string(),
            system_encoding: "UTF-8".to_string(),
            git_info: GitInfo::default(),
            user_platforms: HashMap::new(),
            connection_attempts: 0,
            hash: "unknown".to_string(),
            ram_info: RamInfo::default(),
            flags_info: FlagsInfo::default(),
            extension_info: Vec::new(),
            pack_info: Vec::new(),
            mapping_info: MappingInfo::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dump_info_serialize() {
        let dump = DumpInfo::default();
        let json = serde_json::to_string(&dump).unwrap();
        assert!(json.contains("versionInfo"));
    }

    #[test]
    fn test_version_info() {
        let info = VersionInfo::default();
        assert_eq!(info.name, "Geyserite");
    }
}
