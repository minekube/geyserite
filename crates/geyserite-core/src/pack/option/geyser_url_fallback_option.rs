//! Geyser URL fallback option implementation
//!
//! Ported from: org/geysermc/geyser/pack/option/GeyserUrlFallbackOption.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/pack/option/GeyserUrlFallbackOption.java

use geyserite_api::pack::ResourcePack;

/// Geyser implementation of UrlFallbackOption
///
/// Controls whether to use server-side fallback when a client fails to download
/// a resource pack from a URL. This option is only valid for packs using UrlPackCodec.
#[derive(Debug, Clone)]
pub struct GeyserUrlFallbackOption {
    enabled: bool,
}

impl GeyserUrlFallbackOption {
    pub fn new(enabled: bool) -> Self {
        Self { enabled }
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }

    /// Validates that this option is being applied to a URL-based resource pack.
    ///
    /// # Arguments
    /// * `pack` - The resource pack to validate against
    ///
    /// # Returns
    /// * `Ok(())` if the pack uses UrlPackCodec
    /// * `Err(String)` if the pack uses a different codec type
    pub fn validate(&self, pack: &dyn ResourcePack) -> Result<(), String> {
        if !pack.codec().is_url_codec() {
            return Err(
                "The UrlFallbackOption cannot be set on resource packs not created using the url pack codec!"
                    .to_string(),
            );
        }
        Ok(())
    }
}
