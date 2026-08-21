//! Bedrock entity-definition registry used by standalone entity spawning.
//!
//! Ported from:
//! - org/geysermc/geyser/entity/BedrockEntityDefinition.java
//! - org/geysermc/geyser/entity/CustomBedrockEntityDefinition.java
//! - org/geysermc/geyser/entity/BedrockEntityDefinitions.java
//! Link: https://github.com/GeyserMC/Geyser/tree/8f6a9d20b/core/src/main/java/org/geysermc/geyser/entity

use std::{collections::HashMap, sync::Arc};

use parking_lot::RwLock;

use geyserite_api::{CustomEntityDefinition, GeyserEntityDefinition, Identifier};

/// A built-in Bedrock entity definition and its registered property identities.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BedrockEntityDefinition {
    identifier: Identifier,
    property_identifiers: Vec<Identifier>,
}

impl BedrockEntityDefinition {
    pub fn new(identifier: Identifier, property_identifiers: Vec<Identifier>) -> Self {
        Self { identifier, property_identifiers }
    }
}

impl GeyserEntityDefinition for BedrockEntityDefinition {
    fn identifier(&self) -> &Identifier { &self.identifier }
    fn property_identifiers(&self) -> &[Identifier] { &self.property_identifiers }
    fn vanilla(&self) -> bool { self.identifier.is_vanilla() }
    fn registered(&self) -> bool { true }
}

/// Thread-safe registry frozen after the definition lifecycle event finishes.
///
/// Lookups occur during packet translation while extension registration happens
/// during startup, so registration refuses additions after `freeze` rather than
/// silently accepting entity types which were never announced to Bedrock.
#[derive(Default)]
pub struct BedrockEntityDefinitionRegistry {
    definitions: RwLock<HashMap<Identifier, Arc<dyn GeyserEntityDefinition>>>,
    frozen: RwLock<bool>,
}

impl BedrockEntityDefinitionRegistry {
    pub fn new() -> Self { Self::default() }

    pub fn register_vanilla(&self, definition: BedrockEntityDefinition) -> Result<(), DefinitionRegistrationError> {
        if !definition.vanilla() {
            return Err(DefinitionRegistrationError::ExpectedVanilla(definition.identifier().clone()));
        }
        self.insert(Arc::new(definition))
    }

    pub fn register_custom(&self, mut definition: CustomEntityDefinition) -> Result<Arc<CustomEntityDefinition>, DefinitionRegistrationError> {
        if definition.vanilla() {
            return Err(DefinitionRegistrationError::ExpectedCustom(definition.identifier().clone()));
        }
        if *self.frozen.read() {
            return Err(DefinitionRegistrationError::Frozen);
        }
        let identifier = definition.identifier().clone();
        let mut definitions = self.definitions.write();
        if definitions.contains_key(&identifier) {
            return Err(DefinitionRegistrationError::Duplicate(identifier));
        }
        definition.mark_registered();
        let definition = Arc::new(definition);
        definitions.insert(identifier, definition.clone());
        Ok(definition)
    }

    pub fn get(&self, identifier: &Identifier) -> Option<Arc<dyn GeyserEntityDefinition>> {
        self.definitions.read().get(identifier).cloned()
    }

    pub fn definitions(&self) -> Vec<Arc<dyn GeyserEntityDefinition>> {
        self.definitions.read().values().cloned().collect()
    }

    pub fn custom_definitions(&self) -> Vec<Arc<dyn GeyserEntityDefinition>> {
        self.definitions.read().values().filter(|definition| !definition.vanilla()).cloned().collect()
    }

    pub fn freeze(&self) { *self.frozen.write() = true; }
    pub fn is_frozen(&self) -> bool { *self.frozen.read() }

    fn insert(&self, definition: Arc<dyn GeyserEntityDefinition>) -> Result<(), DefinitionRegistrationError> {
        if *self.frozen.read() {
            return Err(DefinitionRegistrationError::Frozen);
        }
        let identifier = definition.identifier().clone();
        let mut definitions = self.definitions.write();
        if definitions.contains_key(&identifier) {
            return Err(DefinitionRegistrationError::Duplicate(identifier));
        }
        definitions.insert(identifier, definition);
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DefinitionRegistrationError {
    ExpectedVanilla(Identifier),
    ExpectedCustom(Identifier),
    Duplicate(Identifier),
    Frozen,
}

impl std::fmt::Display for DefinitionRegistrationError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ExpectedVanilla(identifier) => write!(formatter, "expected vanilla entity definition: {identifier}"),
            Self::ExpectedCustom(identifier) => write!(formatter, "custom entity definition cannot use minecraft namespace: {identifier}"),
            Self::Duplicate(identifier) => write!(formatter, "entity definition already registered: {identifier}"),
            Self::Frozen => write!(formatter, "entity definitions are frozen after startup"),
        }
    }
}

impl std::error::Error for DefinitionRegistrationError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_definitions_are_registered_once_and_then_frozen() {
        let registry = BedrockEntityDefinitionRegistry::new();
        let definition = CustomEntityDefinition::parse("test:strawberry_cow").unwrap();
        let registered = registry.register_custom(definition).unwrap();
        assert!(registered.registered());
        assert_eq!(registry.custom_definitions().len(), 1);
        assert!(matches!(registry.register_custom(CustomEntityDefinition::parse("test:strawberry_cow").unwrap()), Err(DefinitionRegistrationError::Duplicate(_))));
        registry.freeze();
        assert!(matches!(registry.register_custom(CustomEntityDefinition::parse("test:other").unwrap()), Err(DefinitionRegistrationError::Frozen)));
    }
}
