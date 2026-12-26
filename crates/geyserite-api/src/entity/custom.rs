//! Custom Bedrock entity-definition API.
//!
//! Ported from: org/geysermc/geyser/api/entity/custom/CustomEntityDefinition.java
//! Link: https://github.com/GeyserMC/Geyser/blob/8f6a9d20b/api/src/main/java/org/geysermc/geyser/api/entity/custom/CustomEntityDefinition.java

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use parking_lot::RwLock;

use crate::{
    entity::{
        definition::{GeyserEntityDefinition, ENTITY_DEFINITION_PROVIDER},
        property::EntityPropertyDescriptor,
    },
    util::Identifier,
};

/// A non-vanilla Bedrock entity definition.
///
/// Custom definitions must use a namespace other than `minecraft`; Bedrock
/// clients only know how to render them when an accompanying resource pack
/// provides that entity identifier.
#[derive(Debug)]
pub struct CustomEntityDefinition {
    identifier: Identifier,
    properties: RwLock<Arc<[EntityPropertyDescriptor]>>,
    registered: AtomicBool,
    properties_frozen: AtomicBool,
}

impl CustomEntityDefinition {
    /// Builds an unregistered custom definition.
    pub fn new_unregistered(identifier: Identifier) -> Result<Self, CustomEntityDefinitionError> {
        if identifier.is_vanilla() {
            return Err(CustomEntityDefinitionError::VanillaNamespace(identifier));
        }
        Ok(Self {
            identifier,
            properties: RwLock::new(Arc::new([])),
            registered: AtomicBool::new(false),
            properties_frozen: AtomicBool::new(false),
        })
    }

    /// Parses and builds an unregistered custom definition.
    pub fn of(identifier: Identifier) -> Result<Arc<Self>, CustomEntityDefinitionError> {
        ENTITY_DEFINITION_PROVIDER
            .read()
            .as_ref()
            .ok_or(CustomEntityDefinitionError::ProviderUnavailable)?
            .custom_definition(&identifier)
    }

    /// Parses through the installed provider, preserving canonical identity.
    pub fn parse(identifier: &str) -> Result<Arc<Self>, CustomEntityDefinitionError> {
        let identifier = Identifier::parse(identifier)
            .map_err(CustomEntityDefinitionError::InvalidIdentifier)?;
        Self::of(identifier)
    }

    /// Adds a property during the entity-property lifecycle event. Definitions
    /// are registered first, then their properties are declared, exactly as in
    /// Java's startup sequence.
    pub fn add_property(
        &self,
        property: EntityPropertyDescriptor,
    ) -> Result<(), CustomEntityDefinitionError> {
        if self.properties_frozen.load(Ordering::Acquire) {
            return Err(CustomEntityDefinitionError::PropertiesFrozen(
                self.identifier.clone(),
            ));
        }
        let mut properties = self.properties.write();
        *properties = properties.iter().cloned().chain([property]).collect();
        Ok(())
    }

    /// Marks the definition as registered. This is used by the core registry;
    /// extensions receive only registered definitions after setup has finished.
    pub fn mark_registered(&self) {
        self.registered.store(true, Ordering::Release);
    }

    /// Closes the property-registration lifecycle phase.
    pub fn freeze_properties(&self) {
        self.properties_frozen.store(true, Ordering::Release);
    }
}

impl GeyserEntityDefinition for CustomEntityDefinition {
    fn identifier(&self) -> &Identifier {
        &self.identifier
    }
    fn properties(&self) -> Arc<[EntityPropertyDescriptor]> {
        self.properties.read().clone()
    }
    /// Java's `custom()` definitions are never vanilla
    fn vanilla(&self) -> bool {
        false
    }
    fn registered(&self) -> bool {
        self.registered.load(Ordering::Acquire)
    }
}

/// Construction failure for a custom definition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CustomEntityDefinitionError {
    VanillaNamespace(Identifier),
    InvalidIdentifier(crate::util::IdentifierError),
    ProviderUnavailable,
    PropertiesFrozen(Identifier),
}

impl std::fmt::Display for CustomEntityDefinitionError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::VanillaNamespace(identifier) => write!(
                formatter,
                "custom entity identifiers cannot use the minecraft namespace: {identifier}"
            ),
            Self::InvalidIdentifier(error) => error.fmt(formatter),
            Self::ProviderUnavailable => write!(
                formatter,
                "entity definitions are unavailable before Geyser startup"
            ),
            Self::PropertiesFrozen(identifier) => write!(
                formatter,
                "entity properties are frozen for definition: {identifier}"
            ),
        }
    }
}

impl std::error::Error for CustomEntityDefinitionError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_definition_rejects_minecraft_namespace() {
        let error = CustomEntityDefinition::new_unregistered(
            Identifier::parse("minecraft:not_custom").unwrap(),
        )
        .unwrap_err();
        assert!(matches!(
            error,
            CustomEntityDefinitionError::VanillaNamespace(_)
        ));
    }

    #[test]
    fn custom_definition_is_unregistered_until_registry_accepts_it() {
        let definition =
            CustomEntityDefinition::new_unregistered(Identifier::parse("example:beetle").unwrap())
                .unwrap();
        assert!(!definition.registered());
        definition.mark_registered();
        assert!(definition.registered());
    }
}
