//! Asset utilities for downloading Minecraft client assets
//!
//! Ported from: org/geysermc/geyser/util/AssetUtils.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/AssetUtils.java
//!
//! Handles downloading and caching of Minecraft client assets from Mojang servers.
//! Used for locale files, textures, and other resources.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::RwLock;

/// Asset information from Mojang's asset index
#[derive(Debug, Clone)]
pub struct Asset {
    /// SHA-1 hash of the asset
    pub hash: String,
    /// Size of the asset in bytes
    pub size: i32,
}

impl Asset {
    /// Create a new asset
    pub fn new(hash: impl Into<String>, size: i32) -> Self {
        Self {
            hash: hash.into(),
            size,
        }
    }

    /// Get the URL for downloading this asset from Mojang's servers
    pub fn url(&self) -> String {
        let prefix = &self.hash[..2];
        format!(
            "https://resources.download.minecraft.net/{}/{}",
            prefix, self.hash
        )
    }
}

/// Version download information
#[derive(Debug, Clone)]
pub struct VersionDownload {
    /// SHA-1 hash
    pub sha1: String,
    /// File size
    pub size: i32,
    /// Download URL
    pub url: String,
}

impl VersionDownload {
    /// Create a new version download
    pub fn new(sha1: impl Into<String>, size: i32, url: impl Into<String>) -> Self {
        Self {
            sha1: sha1.into(),
            size,
            url: url.into(),
        }
    }
}

/// Asset index information
#[derive(Debug, Clone)]
pub struct AssetIndex {
    /// Asset index ID
    pub id: String,
    /// SHA-1 hash
    pub sha1: String,
    /// File size
    pub size: i32,
    /// Total size of all assets
    pub total_size: i32,
    /// Download URL
    pub url: String,
}

/// Version information from Mojang
#[derive(Debug, Clone)]
pub struct VersionInfo {
    /// Version ID (e.g., "1.21")
    pub id: String,
    /// Version type (release, snapshot)
    pub version_type: String,
    /// Release time
    pub time: String,
    /// Release time (formatted)
    pub release_time: String,
    /// Asset index
    pub asset_index: Option<AssetIndex>,
    /// Downloads (client, server, etc.)
    pub downloads: HashMap<String, VersionDownload>,
}

/// Latest version information
#[derive(Debug, Clone)]
pub struct LatestVersion {
    /// Latest release version
    pub release: String,
    /// Latest snapshot version
    pub snapshot: String,
}

/// Version manifest from Mojang
#[derive(Debug, Clone)]
pub struct VersionManifest {
    /// Latest version info
    pub latest: LatestVersion,
    /// All versions
    pub versions: Vec<VersionEntry>,
}

/// Entry in the version manifest
#[derive(Debug, Clone)]
pub struct VersionEntry {
    /// Version ID
    pub id: String,
    /// Version type
    pub version_type: String,
    /// URL to version info
    pub url: String,
    /// Time
    pub time: String,
    /// Release time
    pub release_time: String,
}

/// Asset cache for storing downloaded asset information
pub struct AssetCache {
    /// Asset map: name -> Asset
    assets: RwLock<HashMap<String, Asset>>,
    /// Client JAR info
    client_jar_info: RwLock<Option<VersionDownload>>,
}

impl AssetCache {
    /// File name for storing client jar hash
    pub const CLIENT_JAR_HASH_FILE: &'static str = "client_jar.hash";

    /// Create a new asset cache
    pub fn new() -> Self {
        Self {
            assets: RwLock::new(HashMap::new()),
            client_jar_info: RwLock::new(None),
        }
    }

    /// Get an asset by name
    pub fn get_asset(&self, name: &str) -> Option<Asset> {
        self.assets.read().unwrap().get(name).cloned()
    }

    /// Check if an asset is known
    pub fn is_asset_known(&self, name: &str) -> bool {
        self.assets.read().unwrap().contains_key(name)
    }

    /// Add an asset to the cache
    pub fn add_asset(&self, name: String, asset: Asset) {
        self.assets.write().unwrap().insert(name, asset);
    }

    /// Set client JAR info
    pub fn set_client_jar_info(&self, info: VersionDownload) {
        *self.client_jar_info.write().unwrap() = Some(info);
    }

    /// Get client JAR info
    pub fn client_jar_info(&self) -> Option<VersionDownload> {
        self.client_jar_info.read().unwrap().clone()
    }

    /// Get the number of cached assets
    pub fn asset_count(&self) -> usize {
        self.assets.read().unwrap().len()
    }
}

impl Default for AssetCache {
    fn default() -> Self {
        Self::new()
    }
}

/// Save data from an input stream to a file
pub fn save_to_file(location: &PathBuf, data: &[u8]) -> std::io::Result<()> {
    std::fs::write(location, data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_asset_url() {
        let asset = Asset::new("abc123def456", 1000);
        assert!(asset.url().contains("ab/abc123def456"));
    }

    #[test]
    fn test_asset_cache() {
        let cache = AssetCache::new();
        assert!(!cache.is_asset_known("test"));
        
        cache.add_asset("test".to_string(), Asset::new("hash123", 500));
        assert!(cache.is_asset_known("test"));
        assert_eq!(cache.asset_count(), 1);
    }

    #[test]
    fn test_version_download() {
        let download = VersionDownload::new("sha1hash", 1000, "https://example.com/file");
        assert_eq!(download.sha1, "sha1hash");
        assert_eq!(download.size, 1000);
    }
}
