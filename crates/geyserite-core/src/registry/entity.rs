//! Entity registries - manages entity mappings between Java and Bedrock
//!
//! Ported from: org/geysermc/geyser/registry/Registries.java (entity-related)
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/Registries.java
//!
//! This module contains:
//! - Java to Bedrock entity type mappings
//! - Entity identifier lookups
//! - Entity definition registry

use once_cell::sync::Lazy;

use super::MappedRegistry;

/// Entity definition containing Bedrock entity data
///
/// Based on Java's EntityDefinition
#[derive(Debug, Clone)]
pub struct EntityDefinition {
    /// Java entity type identifier
    pub java_type: String,
    /// Bedrock entity identifier
    pub bedrock_identifier: String,
    /// Bedrock entity numeric type ID
    pub bedrock_id: i32,
    /// Entity width (hitbox)
    pub width: f32,
    /// Entity height (hitbox)
    pub height: f32,
    /// Entity eye height offset
    pub eye_height: f32,
}

/// Entity registries holder
///
/// Based on entity-related registries in Java's Registries class
pub struct EntityRegistries;

impl EntityRegistries {
    /// Java entity type to entity definition
    ///
    /// Based on ENTITY_DEFINITIONS in Java
    pub fn entity_definitions() -> &'static MappedRegistry<String, EntityDefinition> {
        static REGISTRY: Lazy<MappedRegistry<String, EntityDefinition>> =
            Lazy::new(MappedRegistry::new);
        &REGISTRY
    }

    /// Java entity identifier to entity definition
    ///
    /// Based on JAVA_ENTITY_IDENTIFIERS in Java
    pub fn java_entity_identifiers() -> &'static MappedRegistry<String, EntityDefinition> {
        static REGISTRY: Lazy<MappedRegistry<String, EntityDefinition>> =
            Lazy::new(MappedRegistry::new);
        &REGISTRY
    }

    /// Bedrock entity numeric ID to Java entity type
    pub fn bedrock_to_java() -> &'static MappedRegistry<i32, String> {
        static REGISTRY: Lazy<MappedRegistry<i32, String>> = Lazy::new(MappedRegistry::new);
        &REGISTRY
    }

    /// Load all entity registries
    ///
    /// This should be called during Geyser initialization.
    /// Data is loaded from entity definitions and mappings.
    pub fn load() {
        // Note: Entity mappings are populated from entity_identifiers.dat and
        // Java entity types. The entity module (entity/definitions.rs) handles
        // EntityDefinition registration. This registry provides lookup by ID.
        // See: EntityRegistries.java and EntityDefinitions.java in Java Geyser.
        tracing::debug!("Entity registries initialized (awaiting data)");
    }
}
