//! URL-based resource pack codec
//!
//! Ported from: org/geysermc/geyser/pack/url/GeyserUrlPackCodec.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/pack/url/GeyserUrlPackCodec.java

use crate::pack::path::GeyserPathPackCodec;
use crate::pack::{GeyserResourcePack, ResourcePackBuilder, ResourcePackHolder};
use crate::registry::loader::ResourcePackLoader;
use crate::registry::Registries;
use crate::text::GeyserLocale;
use crate::GeyserImpl;
use std::io;

/// URL-based resource pack codec
///
/// Downloads resource packs from a URL and uses a path codec as a fallback.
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
    fn new_with_fallback(url: String, fallback: GeyserPathPackCodec) -> Self {
        Self {
            url,
            fallback: Some(fallback),
        }
    }

    /// Returns the SHA256 hash of the resource pack
    ///
    /// # Panics
    /// Panics if create() has not been called yet
    pub fn sha256(&mut self) -> &[u8] {
        self.fallback
            .as_mut()
            .expect("must call create() before attempting to get the sha256!")
            .sha256()
    }

    /// Returns the size of the resource pack file
    ///
    /// # Panics
    /// Panics if create() has not been called yet
    pub fn size(&mut self) -> u64 {
        self.fallback
            .as_mut()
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
    pub fn create(&mut self) -> GeyserResourcePack {
        self.create_builder().build()
    }

    /// Creates a resource pack builder from this codec
    pub fn create_builder(&mut self) -> ResourcePackBuilder {
        if self.fallback.is_none() {
            // Download the pack and wait for completion
            let url = self.url.clone();
            let fallback = ResourcePackLoader::download_pack(&url, false)
                .expect("Failed to download pack");
            self.fallback = Some(fallback);
        }

        ResourcePackLoader::read_pack_url(self)
    }

    /// Tests whether Geyser's "mirror" of the remote pack needs to be updated
    ///
    /// This is triggered if a Bedrock client is unable to download a pack.
    ///
    /// # Arguments
    /// * `holder` - The current resource pack holder with the originally known manifest
    pub fn test_for_changes(&self, holder: &ResourcePackHolder) {
        let url = self.url.clone();

        // Download pack to check for changes
        match ResourcePackLoader::download_pack(&url, true) {
            Ok(backing_path_codec) => {
                let updated_pack = ResourcePackLoader::read_pack(backing_path_codec.path())
                    .content_key(holder.pack().content_key())
                    .build();

                if updated_pack.uuid() == holder.uuid() {
                    let current_version = holder.version().to_string();
                    let updated_version = updated_pack.manifest().header().version().to_string();

                    if current_version == updated_version {
                        GeyserImpl::instance()
                            .logger()
                            .info("No version or pack change detected: Was the resource pack server down?");
                        return;
                    } else {
                        GeyserImpl::instance()
                            .logger()
                            .info(&format!(
                                "Detected a new resource pack version ({}, old version {}) for pack at {}!",
                                updated_version, current_version, url
                            ));
                    }
                } else {
                    GeyserImpl::instance()
                        .logger()
                        .info(&format!("Detected a new resource pack at the url {}!", url));
                    Registries::resource_packs().remove(holder.uuid());
                }

                // Update to new url pack codec (same url, updated fallback), and keep content key
                let pack = updated_pack.with_codec(GeyserUrlPackCodec::new_with_fallback(url.clone(), backing_path_codec));
                // Keep the pack options that were previously set
                Registries::resource_packs().insert(updated_pack.uuid(), holder.with_pack(pack));
            }
            Err(e) => {
                GeyserImpl::instance()
                    .logger()
                    .error_with_error(&GeyserLocale::get_locale_string_log_args("geyser.resource_pack.broken", &[&url]), &e);
                Registries::resource_packs().remove(holder.uuid());
            }
        }
    }
}
