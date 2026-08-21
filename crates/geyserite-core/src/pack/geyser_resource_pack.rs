//! Geyser's implementation of ResourcePack
//!
//! Ported from: org/geysermc/geyser/pack/GeyserResourcePack.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/pack/GeyserResourcePack.java

use geyserite_api::pack::{PackCodec, ResourcePack, ResourcePackManifest};
use crate::pack::GeyserResourcePackManifest;
use std::sync::Arc;
use uuid::Uuid;

/// The size of each chunk to use when sending resource packs to clients in bytes
pub const CHUNK_SIZE: usize = 1024 * 256;

/// Geyser's concrete implementation of ResourcePack
///
/// Ported from: org/geysermc/geyser/pack/GeyserResourcePack.java
#[derive(Clone)]
pub struct GeyserResourcePack {
    codec: Arc<dyn PackCodec>,
    manifest: GeyserResourcePackManifest,
    content_key: String,
}

impl GeyserResourcePack {
    /// Create a new GeyserResourcePack
    pub fn new(
        codec: Arc<dyn PackCodec>,
        manifest: GeyserResourcePackManifest,
        content_key: String,
    ) -> Self {
        Self {
            codec,
            manifest,
            content_key,
        }
    }

    /// Get the pack codec
    pub fn codec(&self) -> &Arc<dyn PackCodec> {
        &self.codec
    }

    /// Get the manifest
    pub fn manifest(&self) -> &GeyserResourcePackManifest {
        &self.manifest
    }

    /// Get the content key
    pub fn content_key(&self) -> &str {
        &self.content_key
    }

    /// Get the UUID from the manifest
    pub fn uuid(&self) -> Uuid {
        self.manifest.header.uuid
    }

    /// Create a new instance with a different content key
    pub fn with_content_key(mut self, content_key: String) -> Self {
        self.content_key = content_key;
        self
    }

    /// Create a new instance with a different codec
    pub fn with_codec(mut self, codec: Arc<dyn PackCodec>) -> Self {
        self.codec = codec;
        self
    }

    /// Create a new instance with a different manifest
    pub fn with_manifest(mut self, manifest: GeyserResourcePackManifest) -> Self {
        self.manifest = manifest;
        self
    }
}

// Implement ResourcePack trait for GeyserResourcePack
impl ResourcePack for GeyserResourcePack {
    fn codec(&self) -> &dyn PackCodec {
        self.codec.as_ref()
    }

    fn manifest(&self) -> &dyn ResourcePackManifest {
        &self.manifest
    }

    fn content_key(&self) -> &str {
        &self.content_key
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// Builder for GeyserResourcePack
pub struct GeyserResourcePackBuilder {
    codec: Arc<dyn PackCodec>,
    manifest: GeyserResourcePackManifest,
    content_key: String,
}

impl GeyserResourcePackBuilder {
    /// Create a new builder with codec and manifest
    pub fn new(codec: Arc<dyn PackCodec>, manifest: GeyserResourcePackManifest) -> Self {
        Self {
            codec,
            manifest,
            content_key: String::new(),
        }
    }

    /// Create a new builder with codec, manifest, and content key
    pub fn with_content_key(
        codec: Arc<dyn PackCodec>,
        manifest: GeyserResourcePackManifest,
        content_key: String,
    ) -> Self {
        Self {
            codec,
            manifest,
            content_key,
        }
    }

    /// Get the manifest
    pub fn manifest(&self) -> &GeyserResourcePackManifest {
        &self.manifest
    }

    /// Get the codec
    pub fn codec(&self) -> &Arc<dyn PackCodec> {
        &self.codec
    }

    /// Get the current content key
    pub fn content_key_ref(&self) -> &str {
        &self.content_key
    }

    /// Set the content key
    pub fn content_key(mut self, content_key: String) -> Self {
        self.content_key = content_key;
        self
    }

    /// Build the GeyserResourcePack
    pub fn build(self) -> GeyserResourcePack {
        GeyserResourcePack::new(self.codec, self.manifest, self.content_key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use geyserite_api::pack_codec::ReadSeek;
    use std::io::Cursor;

    // Mock PackCodec for testing
    struct MockPackCodec {
        sha256: [u8; 32],
    }

    impl MockPackCodec {
        fn new() -> Self {
            Self { sha256: [0u8; 32] }
        }
    }

    impl PackCodec for MockPackCodec {
        fn sha256(&self) -> Vec<u8> {
            self.sha256.to_vec()
        }

        fn size(&self) -> u64 {
            0
        }

        fn serialize(&self) -> std::io::Result<Box<dyn ReadSeek>> {
            Ok(Box::new(Cursor::new(Vec::new())))
        }
    }

    fn create_test_manifest() -> GeyserResourcePackManifest {
        serde_json::from_str(
            r#"{
                "format_version": 2,
                "header": {
                    "name": "Test Pack",
                    "description": "A test pack",
                    "uuid": "12345678-1234-1234-1234-123456789012",
                    "version": [1, 0, 0],
                    "min_engine_version": [1, 19, 0]
                },
                "modules": [
                    {
                        "type": "resources",
                        "uuid": "87654321-4321-4321-4321-210987654321",
                        "version": [1, 0, 0],
                        "description": "Test resources"
                    }
                ]
            }"#,
        )
        .unwrap()
    }

    #[test]
    fn test_create_resource_pack() {
        let codec = Arc::new(MockPackCodec::new()) as Arc<dyn PackCodec>;
        let manifest = create_test_manifest();
        let pack = GeyserResourcePack::new(codec, manifest, String::new());

        assert_eq!(pack.content_key(), "");
        assert_eq!(pack.manifest().header.name, "Test Pack");
    }

    #[test]
    fn test_builder() {
        let codec = Arc::new(MockPackCodec::new()) as Arc<dyn PackCodec>;
        let manifest = create_test_manifest();

        let pack = GeyserResourcePackBuilder::new(codec.clone(), manifest.clone())
            .content_key("test_key".to_string())
            .build();

        assert_eq!(pack.content_key(), "test_key");
        assert_eq!(pack.manifest().header.name, "Test Pack");
    }

    #[test]
    fn test_with_methods() {
        let codec = Arc::new(MockPackCodec::new()) as Arc<dyn PackCodec>;
        let manifest = create_test_manifest();

        let pack = GeyserResourcePack::new(codec, manifest, String::new());
        let pack = pack.with_content_key("new_key".to_string());

        assert_eq!(pack.content_key(), "new_key");
    }

    #[test]
    fn test_chunk_size() {
        assert_eq!(CHUNK_SIZE, 1024 * 256);
    }
}
