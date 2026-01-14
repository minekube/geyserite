//! Geyser URL fallback option implementation
//!
//! Ported from: org/geysermc/geyser/pack/option/GeyserUrlFallbackOption.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/pack/option/GeyserUrlFallbackOption.java

/// Geyser implementation of UrlFallbackOption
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

    pub fn validate(&self) -> Result<(), String> {
        // TODO: Validate that pack.codec() is UrlPackCodec
        // For now, accept all
        Ok(())
    }
}
