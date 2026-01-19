//! Particle types registry loader
//!
//! Ported from: org/geysermc/geyser/registry/loader/ParticleTypesRegistryLoader.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/loader/ParticleTypesRegistryLoader.java

use serde::Deserialize;
use std::collections::HashMap;

use crate::GeyserImpl;

/// Mapping between Java and Bedrock particle types
///
/// Particles can be translated using either:
/// - `level_event_type`: A level event that plays the particle effect
/// - `bedrock_id`: A direct Bedrock particle identifier
///
/// Some particles have both, allowing for different translation strategies.
#[derive(Debug, Clone)]
pub struct ParticleMapping {
    /// The Bedrock level event type (e.g., "VILLAGER_ANGRY", "TERRAIN")
    pub level_event_type: Option<String>,
    /// The direct Bedrock particle identifier (e.g., "minecraft:villager_angry")
    pub bedrock_id: Option<String>,
}

/// JSON structure for particle mapping entries
#[derive(Debug, Deserialize)]
struct ParticleMappingJson {
    #[serde(rename = "eventType")]
    event_type: Option<String>,
    #[serde(rename = "bedrockId")]
    bedrock_id: Option<String>,
}

/// Loads particle type mappings from JSON resources
pub struct ParticleTypesRegistryLoader;

impl ParticleTypesRegistryLoader {
    /// Loads particle mappings from the embedded particles.json resource.
    ///
    /// Returns a map from Java particle type names (uppercase, e.g., "ANGRY_VILLAGER")
    /// to their Bedrock equivalents.
    pub fn load() -> HashMap<String, ParticleMapping> {
        let json_data = include_str!("../../../../../resources/mappings/particles.json");
        Self::load_from_str(json_data)
    }

    /// Loads particle mappings from a JSON string.
    fn load_from_str(json_data: &str) -> HashMap<String, ParticleMapping> {
        let mut particles = HashMap::new();

        let parsed: HashMap<String, ParticleMappingJson> = match serde_json::from_str(json_data) {
            Ok(p) => p,
            Err(e) => {
                tracing::error!("Failed to parse particles.json: {}", e);
                return particles;
            }
        };

        for (key, value) in parsed {
            // Skip particles with no Bedrock equivalent (both fields are None)
            if value.event_type.is_none() && value.bedrock_id.is_none() {
                GeyserImpl::instance().logger().debug(&format!(
                    "Skipping particle mapping {} because no Bedrock equivalent exists.",
                    key
                ));
                continue;
            }

            particles.insert(
                key,
                ParticleMapping {
                    level_event_type: value.event_type,
                    bedrock_id: value.bedrock_id,
                },
            );
        }

        particles
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_load_particles() {
        let particles = ParticleTypesRegistryLoader::load();

        // Check that we loaded some particles
        assert!(!particles.is_empty());

        // Check a specific particle mapping
        let angry_villager = particles.get("ANGRY_VILLAGER").expect("ANGRY_VILLAGER should exist");
        assert_eq!(angry_villager.level_event_type, Some("VILLAGER_ANGRY".to_string()));
        assert_eq!(angry_villager.bedrock_id, Some("minecraft:villager_angry".to_string()));

        // Check a particle with only bedrock_id
        let ash = particles.get("ASH").expect("ASH should exist");
        assert_eq!(ash.level_event_type, None);
        assert_eq!(ash.bedrock_id, Some("geyseropt:ash".to_string()));

        // Check a particle with only event_type
        let dust = particles.get("DUST").expect("DUST should exist");
        assert_eq!(dust.level_event_type, Some("RED_DUST".to_string()));
        assert_eq!(dust.bedrock_id, None);

        // Particles with no Bedrock equivalent should be skipped
        assert!(particles.get("BLOCK_MARKER").is_none());
    }
}
