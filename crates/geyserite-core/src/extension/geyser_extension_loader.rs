//! Geyser extension loader
//!
//! Ported from: org/geysermc/geyser/extension/GeyserExtensionLoader.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/extension/GeyserExtensionLoader.java

/// Loads Geyser extensions from the extensions directory
pub struct GeyserExtensionLoader {
    // TODO: Add fields for extension path, classloaders, etc.
}

impl GeyserExtensionLoader {
    pub fn new() -> Self {
        Self {}
    }

    /// Loads all extensions from the extensions directory
    pub fn load_all_extensions(&mut self) -> Vec<Box<dyn std::any::Any>> {
        // TODO: Implement extension loading
        // - Scan extensions directory
        // - Load extension JAR files or WASM modules
        // - Parse extension metadata
        // - Create extension instances
        tracing::debug!("Loading extensions from directory");
        Vec::new()
    }

    /// Loads a single extension by path
    pub fn load_extension(&mut self, _path: &str) -> Result<Box<dyn std::any::Any>, String> {
        // TODO: Implement single extension loading
        Err("Extension loading not yet implemented".to_string())
    }
}

impl Default for GeyserExtensionLoader {
    fn default() -> Self {
        Self::new()
    }
}
