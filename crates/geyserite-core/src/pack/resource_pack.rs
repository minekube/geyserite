//! Resource pack types
//!
//! Ported from: org/geysermc/geyser/api/pack/ResourcePack.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/pack/ResourcePack.java

use std::sync::Arc;
use uuid::Uuid;

use super::codec::PackCodec;
use super::manifest::ResourcePackManifest;

/// Resource pack sent to Bedrock clients
///
/// Ported from: org/geysermc/geyser/api/pack/ResourcePack.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/pack/ResourcePack.java
#[derive(Clone)]
pub struct ResourcePack {
    /// Pack codec for reading pack data
    codec: Arc<dyn PackCodec>,
    /// Pack manifest
    manifest: ResourcePackManifest,
    /// Content key for encrypted packs
    content_key: String,
}

impl ResourcePack {
    /// Create a new resource pack
    pub fn new(codec: Arc<dyn PackCodec>, manifest: ResourcePackManifest) -> Self {
        Self {
            codec,
            manifest,
            content_key: String::new(),
        }
    }

    /// Create with a content key
    pub fn with_content_key(
        codec: Arc<dyn PackCodec>,
        manifest: ResourcePackManifest,
        content_key: impl Into<String>,
    ) -> Self {
        Self {
            codec,
            manifest,
            content_key: content_key.into(),
        }
    }

    /// Get the pack codec
    pub fn codec(&self) -> &Arc<dyn PackCodec> {
        &self.codec
    }

    /// Get the pack manifest
    pub fn manifest(&self) -> &ResourcePackManifest {
        &self.manifest
    }

    /// Get the content key (empty string if not encrypted)
    pub fn content_key(&self) -> &str {
        &self.content_key
    }

    /// Get the pack UUID (shortcut for manifest header UUID)
    pub fn uuid(&self) -> Uuid {
        self.manifest.header.uuid
    }

    /// Create a builder
    pub fn builder(codec: Arc<dyn PackCodec>, manifest: ResourcePackManifest) -> ResourcePackBuilder {
        ResourcePackBuilder::new(codec, manifest)
    }
}

impl std::fmt::Debug for ResourcePack {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ResourcePack")
            .field("uuid", &self.uuid())
            .field("name", &self.manifest.header.name)
            .field("version", &self.manifest.header.version)
            .finish()
    }
}

/// Builder for resource packs
pub struct ResourcePackBuilder {
    codec: Arc<dyn PackCodec>,
    manifest: ResourcePackManifest,
    content_key: String,
}

impl ResourcePackBuilder {
    /// Create a new builder
    pub fn new(codec: Arc<dyn PackCodec>, manifest: ResourcePackManifest) -> Self {
        Self {
            codec,
            manifest,
            content_key: String::new(),
        }
    }

    /// Get the manifest
    pub fn manifest(&self) -> &ResourcePackManifest {
        &self.manifest
    }

    /// Get the codec
    pub fn codec(&self) -> &Arc<dyn PackCodec> {
        &self.codec
    }

    /// Get the current content key
    pub fn content_key(&self) -> &str {
        &self.content_key
    }

    /// Set the content key
    pub fn with_content_key(mut self, content_key: impl Into<String>) -> Self {
        self.content_key = content_key.into();
        self
    }

    /// Build the resource pack
    pub fn build(self) -> ResourcePack {
        ResourcePack {
            codec: self.codec,
            manifest: self.manifest,
            content_key: self.content_key,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::manifest::{ManifestHeader, ManifestVersion};

    // Mock codec for testing
    struct MockCodec;
    
    impl PackCodec for MockCodec {
        fn sha256(&self) -> &[u8] {
            &[0u8; 32]
        }
        
        fn size(&self) -> u64 {
            1024
        }
        
        fn serialize(&self) -> std::io::Result<Box<dyn std::io::Read + Send>> {
            Ok(Box::new(std::io::empty()))
        }
    }

    #[test]
    fn test_resource_pack() {
        let codec = Arc::new(MockCodec);
        let header = ManifestHeader::new(
            Uuid::new_v4(),
            ManifestVersion::new(1, 0, 0),
            "Test Pack",
            "Description",
        );
        let manifest = ResourcePackManifest::new(header);
        
        let pack = ResourcePack::new(codec, manifest);
        assert_eq!(pack.manifest().header.name, "Test Pack");
        assert!(pack.content_key().is_empty());
    }

    #[test]
    fn test_builder() {
        let codec = Arc::new(MockCodec);
        let header = ManifestHeader::new(
            Uuid::new_v4(),
            ManifestVersion::new(1, 0, 0),
            "Test Pack",
            "Description",
        );
        let manifest = ResourcePackManifest::new(header);
        
        let pack = ResourcePack::builder(codec, manifest)
            .with_content_key("secret_key")
            .build();
        
        assert_eq!(pack.content_key(), "secret_key");
    }
}
