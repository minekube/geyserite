//! Particle types registry loader
//!
//! Ported from: org/geysermc/geyser/registry/loader/ParticleTypesRegistryLoader.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/loader/ParticleTypesRegistryLoader.java

use std::collections::HashMap;

/// Mapping between Java and Bedrock particle types
#[derive(Debug, Clone)]
pub struct ParticleMapping {
    pub bedrock_id: Option<String>,
    pub level_event_type: Option<String>,
}

/// Loads particle type mappings from JSON resources
pub struct ParticleTypesRegistryLoader;

impl ParticleTypesRegistryLoader {
    pub fn load(&self, _input: &str) -> HashMap<String, ParticleMapping> {
        // TODO: Load particle mappings from particles.json resource
        // - Parse JSON file
        // - Map Java ParticleType enum values to Bedrock equivalents
        // - Handle both direct particle IDs and level event types
        // - Skip particles with no Bedrock equivalent
        HashMap::new()
    }
}
