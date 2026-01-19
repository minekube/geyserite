//! URL-based resource pack codec
//!
//! Ported from: org/geysermc/geyser/pack/url/GeyserUrlPackCodec.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/pack/url/GeyserUrlPackCodec.java

use crate::pack::path::GeyserPathPackCodec;
use crate::pack::{GeyserResourcePack, ResourcePackHolder};
use crate::registry::loader::ResourcePackLoader;
use crate::GeyserImpl;
use geyserite_api::pack::{PackCodec, ReadSeek};
use std::io;

/// URL-based resource pack codec
///
/// Downloads resource packs from a URL and uses a path codec as a fallback.
#[derive(Clone)]
pub struct GeyserUrlPackCodec {
    url: String,
    fallback: Option<GeyserPathPackCodec>,
}

impl GeyserUrlPackCodec {
    /// Creates a new URL pack codec
    ///
    /// # Arguments
    /// * `url` - The URL to download the pack from
    ///
    /// # Panics
    /// Panics if the URL is invalid
    pub fn new(url: String) -> Self {
        Self {
            url,
            fallback: None,
        }
    }

    /// Creates a new URL pack codec with a fallback
    ///
    /// # Arguments
    /// * `url` - The URL to download the pack from
    /// * `fallback` - The path codec to use as a fallback
    pub fn new_with_fallback(url: String, fallback: GeyserPathPackCodec) -> Self {
        Self {
            url,
            fallback: Some(fallback),
        }
    }

    /// Creates a new URL pack codec with a path to the downloaded pack
    ///
    /// # Arguments
    /// * `url` - The URL the pack was downloaded from
    /// * `path` - The path to the downloaded pack file
    pub fn new_with_path(url: String, path: std::path::PathBuf) -> Self {
        Self {
            url,
            fallback: Some(GeyserPathPackCodec::new(path)),
        }
    }

    /// Returns the SHA256 hash of the resource pack
    ///
    /// # Panics
    /// Panics if create() has not been called yet
    pub fn sha256(&self) -> Vec<u8> {
        self.fallback
            .as_ref()
            .expect("must call create() before attempting to get the sha256!")
            .sha256()
    }

    /// Returns the size of the resource pack file
    ///
    /// # Panics
    /// Panics if create() has not been called yet
    pub fn size(&self) -> u64 {
        self.fallback
            .as_ref()
            .expect("must call create() before attempting to get the size!")
            .size()
    }

    /// Serializes the resource pack to a seekable byte channel
    ///
    /// # Panics
    /// Panics if create() has not been called yet
    pub fn serialize(&self) -> io::Result<std::fs::File> {
        self.fallback
            .as_ref()
            .expect("must call create() before attempting to serialize!!")
            .serialize()
    }

    /// Returns the URL of the resource pack
    pub fn url(&self) -> &str {
        &self.url
    }

    /// Returns the fallback path codec
    pub fn fallback(&self) -> Option<&GeyserPathPackCodec> {
        self.fallback.as_ref()
    }

    /// Creates a resource pack from this codec
    ///
    /// Note: This is a simplified implementation - the full implementation
    /// requires async support for downloading packs.
    pub fn create(&mut self) -> Result<GeyserResourcePack, String> {
        if self.fallback.is_some() {
            ResourcePackLoader::read_pack_from_url(self)
        } else {
            Err("Fallback not set - must download pack first".to_string())
        }
    }

    /// Tests whether Geyser's "mirror" of the remote pack needs to be updated
    ///
    /// This is triggered if a Bedrock client is unable to download a pack.
    ///
    /// # Arguments
    /// * `_holder` - The current resource pack holder with the originally known manifest
    pub fn test_for_changes(&self, _holder: &ResourcePackHolder) {
        // TODO: Implement test_for_changes when async download support is available
        // This method needs to:
        // 1. Download the pack from the URL
        // 2. Compare versions with the holder
        // 3. Update the registry if versions differ
        GeyserImpl::instance()
            .logger()
            .debug("test_for_changes not yet implemented for URL packs");
    }
}

impl PackCodec for GeyserUrlPackCodec {
    fn sha256(&self) -> Vec<u8> {
        self.fallback
            .as_ref()
            .expect("must call create() before attempting to get the sha256!")
            .sha256()
    }

    fn size(&self) -> u64 {
        self.fallback
            .as_ref()
            .expect("must call create() before attempting to get the size!")
            .size()
    }

    fn serialize(&self) -> io::Result<Box<dyn ReadSeek>> {
        let fallback = self.fallback
            .as_ref()
            .expect("must call create() before attempting to serialize!");
        // Explicitly call the trait method, not the inherent method
        PackCodec::serialize(fallback)
    }

    fn is_url_codec(&self) -> bool {
        true
    }
}

impl geyserite_api::pack::UrlPackCodec for GeyserUrlPackCodec {
    fn url(&self) -> &str {
        &self.url
    }
}
