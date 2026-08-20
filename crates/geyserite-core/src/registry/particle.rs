//! Particle registries - manages particle mappings between Java and Bedrock
//!
//! Ported from: org/geysermc/geyser/registry/Registries.java (particle-related)
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/Registries.java
//!
//! This module contains:
//! - Java to Bedrock particle mappings
//! - Level event type translations for particles

use std::collections::HashMap;
use once_cell::sync::Lazy;
use serde::Deserialize;

use super::MappedRegistry;
use super::types::ParticleMapping;

/// JSON structure for particle mapping entries
#[derive(Debug, Deserialize)]
struct ParticleMappingJson {
    /// Bedrock particle/level event type
    #[serde(rename = "eventType")]
    event_type: Option<String>,
    /// Bedrock particle identifier
    #[serde(rename = "bedrockId")]
    bedrock_id: Option<String>,
}

/// Particle registries holder
///
/// Based on PARTICLES registry in Java's Registries class
pub struct ParticleRegistries;

impl ParticleRegistries {
    /// Java particle type to particle mapping
    ///
    /// Maps Java particle types (e.g., "ANGRY_VILLAGER") to their Bedrock equivalents
    pub fn particles() -> &'static MappedRegistry<String, ParticleMapping> {
        static REGISTRY: Lazy<MappedRegistry<String, ParticleMapping>> =
            Lazy::new(MappedRegistry::new);
        &REGISTRY
    }

    /// Load all particle registries
    ///
    /// This should be called during Geyser initialization.
    /// Data is loaded from the mappings JSON files.
    pub fn load() {
        let json = include_str!("../../../../resources/mappings/particles.json");

        match serde_json::from_str::<HashMap<String, ParticleMappingJson>>(json) {
            Ok(mappings) => {
                let registry = Self::particles();
                let mut count = 0;
                let mut skipped = 0;

                for (java_particle, mapping_json) in mappings {
                    // Skip particles that have no Bedrock equivalent
                    if mapping_json.event_type.is_none() && mapping_json.bedrock_id.is_none() {
                        tracing::debug!("Skipping particle {} - no Bedrock equivalent", java_particle);
                        skipped += 1;
                        continue;
                    }

                    let particle_mapping = ParticleMapping::new(
                        mapping_json.event_type,
                        mapping_json.bedrock_id,
                    );

                    registry.register(java_particle, particle_mapping);
                    count += 1;
                }

                tracing::info!("Loaded {} particle mappings ({} skipped)", count, skipped);
            }
            Err(e) => {
                tracing::error!("Failed to load particle mappings: {}", e);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Once;

    static INIT: Once = Once::new();

    /// Loads the real particles.json into the real `ParticleRegistries::particles()` registry
    /// exactly once per test binary (the registry is a process-wide `Lazy` static).
    fn ensure_loaded() {
        INIT.call_once(ParticleRegistries::load);
    }

    #[test]
    fn test_load_particles() {
        ensure_loaded();
        let particles = ParticleRegistries::particles();

        // Check a specific particle mapping with both an event type and a bedrock id
        let angry_villager = particles
            .get(&"ANGRY_VILLAGER".to_string())
            .expect("ANGRY_VILLAGER should exist");
        assert_eq!(angry_villager.level_event_type, Some("VILLAGER_ANGRY".to_string()));
        assert_eq!(
            angry_villager.bedrock_identifier,
            Some("minecraft:villager_angry".to_string())
        );

        // Check a particle with only a bedrock id
        let ash = particles.get(&"ASH".to_string()).expect("ASH should exist");
        assert_eq!(ash.level_event_type, None);
        assert_eq!(ash.bedrock_identifier, Some("geyseropt:ash".to_string()));

        // Check a particle with only an event type
        let dust = particles.get(&"DUST".to_string()).expect("DUST should exist");
        assert_eq!(dust.level_event_type, Some("RED_DUST".to_string()));
        assert_eq!(dust.bedrock_identifier, None);

        // Particles with no Bedrock equivalent should be skipped entirely
        assert!(particles.get(&"BLOCK_MARKER".to_string()).is_none());
    }
}
