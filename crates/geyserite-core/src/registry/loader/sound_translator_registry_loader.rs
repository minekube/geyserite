//! Sound translator registry loader
//!
//! Ported from: org/geysermc/geyser/registry/loader/SoundTranslatorRegistryLoader.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/loader/SoundTranslatorRegistryLoader.java

use crate::translator::sound::SoundInteractionTranslator;
use std::any::Any;

/// Loads sound handlers from the given classpath
///
/// In Java, this uses reflection to find classes annotated with @SoundTranslator.
/// In Rust, sound translators are registered directly in the registry.
pub struct SoundTranslatorRegistryLoader;

impl SoundTranslatorRegistryLoader {
    /// Creates a new sound translator registry loader
    pub fn new() -> Self {
        Self
    }

    /// Loads sound translators
    ///
    /// In the Java version, this uses reflection to scan for @SoundTranslator annotations.
    /// In Rust, we use direct registration instead.
    ///
    /// # Returns
    /// Vec of boxed sound interaction translators
    pub fn load(&self) -> Vec<Box<dyn Any>> {
        // In Rust, sound translators are registered directly rather than
        // discovered via reflection. This method exists for API compatibility
        // but the actual registration happens in the registry initialization.
        Vec::new()
    }
}
