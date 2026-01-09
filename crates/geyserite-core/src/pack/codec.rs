//! Pack codec for resource pack loading
//!
//! Ported from: org/geysermc/geyser/api/pack/PackCodec.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/pack/PackCodec.java

use std::io::{Read, Seek};
use std::path::PathBuf;

/// Pack codec trait for reading resource packs
///
/// Provides a common interface for reading resource packs from different sources.
///
/// Ported from: org/geysermc/geyser/api/pack/PackCodec.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/pack/PackCodec.java
pub trait PackCodec: Send + Sync {
    /// Get the SHA256 hash of the resource pack
    fn sha256(&self) -> &[u8];

    /// Get the size of the resource pack in bytes
    fn size(&self) -> u64;

    /// Serialize the pack into a readable stream
    fn serialize(&self) -> std::io::Result<Box<dyn Read + Send>>;
}

/// Path-based pack codec for local files
#[derive(Debug, Clone)]
pub struct PathPackCodec {
    /// Path to the resource pack
    pub path: PathBuf,
    /// Cached SHA256 hash
    sha256: Vec<u8>,
    /// Cached file size
    file_size: u64,
}

impl PathPackCodec {
    /// Create a new path pack codec
    pub fn new(path: PathBuf) -> std::io::Result<Self> {
        let metadata = std::fs::metadata(&path)?;
        let file_size = metadata.len();

        // SHA256 hash will be computed lazily or set externally
        // For now, use an empty hash that can be populated later
        let sha256 = Vec::new();

        Ok(Self {
            path,
            sha256,
            file_size,
        })
    }

    /// Create with a pre-computed SHA256 hash
    pub fn with_hash(path: PathBuf, sha256: Vec<u8>) -> std::io::Result<Self> {
        let metadata = std::fs::metadata(&path)?;
        let file_size = metadata.len();

        Ok(Self {
            path,
            sha256,
            file_size,
        })
    }

    /// Get the path to the resource pack
    pub fn path(&self) -> &PathBuf {
        &self.path
    }
}

impl PackCodec for PathPackCodec {
    fn sha256(&self) -> &[u8] {
        &self.sha256
    }

    fn size(&self) -> u64 {
        self.file_size
    }

    fn serialize(&self) -> std::io::Result<Box<dyn Read + Send>> {
        let file = std::fs::File::open(&self.path)?;
        Ok(Box::new(file))
    }
}

/// URL-based pack codec for remote packs
#[derive(Debug, Clone)]
pub struct UrlPackCodec {
    /// URL to the resource pack
    pub url: String,
    /// Cached SHA256 hash
    sha256: Vec<u8>,
    /// Cached content size
    content_size: u64,
    /// Local cache path (after download)
    cache_path: Option<PathBuf>,
}

impl UrlPackCodec {
    /// Create a new URL pack codec (without downloading yet)
    pub fn new(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            sha256: Vec::new(),
            content_size: 0,
            cache_path: None,
        }
    }

    /// Get the URL
    pub fn url(&self) -> &str {
        &self.url
    }

    /// Set the cache path after download
    pub fn set_cache_path(&mut self, path: PathBuf, sha256: Vec<u8>, size: u64) {
        self.cache_path = Some(path);
        self.sha256 = sha256;
        self.content_size = size;
    }
}

impl PackCodec for UrlPackCodec {
    fn sha256(&self) -> &[u8] {
        &self.sha256
    }

    fn size(&self) -> u64 {
        self.content_size
    }

    fn serialize(&self) -> std::io::Result<Box<dyn Read + Send>> {
        if let Some(ref path) = self.cache_path {
            let file = std::fs::File::open(path)?;
            Ok(Box::new(file))
        } else {
            Err(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "Pack not downloaded yet",
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_url_codec() {
        let codec = UrlPackCodec::new("https://example.com/pack.zip");
        assert_eq!(codec.url(), "https://example.com/pack.zip");
        assert!(codec.sha256().is_empty()); // Not downloaded yet
    }
}
