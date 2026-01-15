//! Entity definitions registry
//!
//! Ported from: org/geysermc/geyser/entity/EntityDefinitions.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/EntityDefinitions.java

use crate::entity::definitions::EntityDefinition;
use std::collections::HashMap;
use once_cell::sync::Lazy;

/// Global entity definitions registry
pub static ENTITY_DEFINITIONS: Lazy<HashMap<String, EntityDefinition>> = Lazy::new(|| {
    // TODO: Populate with entity definitions
    HashMap::new()
});

/// Gets an entity definition by identifier
pub fn get_entity_definition(identifier: &str) -> Option<&EntityDefinition> {
    ENTITY_DEFINITIONS.get(identifier)
}

/// Registers an entity definition
pub fn register_entity_definition(identifier: impl Into<String>, definition: EntityDefinition) {
    // TODO: Implement proper registration when we have mutable registry
    let _ = (identifier.into(), definition);
}

/// Initialize all entity definitions
pub fn init_entity_definitions() {
    // TODO: Initialize all entity definitions
    // - Register vanilla entities
    // - Register custom entities from extensions
    // - Set up entity factories
}
