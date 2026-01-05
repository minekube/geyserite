//! Sound registries - manages sound mappings between Java and Bedrock
//!
//! Ported from: org/geysermc/geyser/registry/Registries.java (sound-related)
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/Registries.java
//!
//! This module contains:
//! - Java to Bedrock sound mappings
//! - Sound event translations
//! - Level event sound mappings

use once_cell::sync::Lazy;

use super::MappedRegistry;
use super::types::SoundMapping;

/// Sound registries holder
///
/// Based on sound-related registries in Java's Registries class
pub struct SoundRegistries;

impl SoundRegistries {
    /// Java sound identifier to sound mapping
    ///
    /// Based on SOUNDS in Java
    /// Maps Java sound identifiers (e.g., "minecraft:entity.player.hurt")
    /// to their Bedrock equivalents
    pub fn sounds() -> &'static MappedRegistry<String, SoundMapping> {
        static REGISTRY: Lazy<MappedRegistry<String, SoundMapping>> =
            Lazy::new(MappedRegistry::new);
        &REGISTRY
    }

    /// Bedrock sound string to Java sound identifier
    ///
    /// Reverse mapping for translating Bedrock sounds back to Java
    pub fn bedrock_to_java() -> &'static MappedRegistry<String, String> {
        static REGISTRY: Lazy<MappedRegistry<String, String>> = Lazy::new(MappedRegistry::new);
        &REGISTRY
    }

    /// Load all sound registries
    ///
    /// This should be called during Geyser initialization.
    /// Data is loaded from the mappings JSON files.
    pub fn load() {
        // TODO: Load sound mappings from resources/mappings/sounds.json
        // For now, registries are empty and will be populated later
        tracing::debug!("Sound registries initialized (awaiting data)");
    }
}
