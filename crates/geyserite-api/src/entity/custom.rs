//! Custom Bedrock entity-definition API.
//!
//! Ported from: org/geysermc/geyser/api/entity/custom/CustomEntityDefinition.java
//! Link: https://github.com/GeyserMC/Geyser/blob/8f6a9d20b/api/src/main/java/org/geysermc/geyser/api/entity/custom/CustomEntityDefinition.java

use crate::{entity::definition::GeyserEntityDefinition, util::Identifier};

/// A non-vanilla Bedrock entity definition.
///
/// Custom definitions must use a namespace other than `minecraft`; Bedrock
/// clients only know how to render them when an accompanying resource pack
/// provides that entity identifier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomEntityDefinition {
    identifier: Identifier,
    property_identifiers: Vec<Identifier>,
    registered: bool,
}

impl CustomEntityDefinition {
    /// Builds an unregistered custom definition.
    pub fn new(identifier: Identifier) -> Result<Self, CustomEntityDefinitionError> {
        if identifier.is_vanilla() {
            return Err(CustomEntityDefinitionError::VanillaNamespace(identifier));
        }
        Ok(Self { identifier, property_identifiers: Vec::new(), registered: false })
    }

    /// Parses and builds an unregistered custom definition.
    pub fn parse(identifier: &str) -> Result<Self, CustomEntityDefinitionError> {
        let identifier = Identifier::parse(identifier).map_err(CustomEntityDefinitionError::InvalidIdentifier)?;
        Self::new(identifier)
    }

    /// Adds a property which has been registered during entity-definition setup.
    pub fn with_property_identifier(mut self, identifier: Identifier) -> Self {
        self.property_identifiers.push(identifier);
        self
    }

    /// Marks the definition as registered. This is used by the core registry;
    /// extensions receive only registered definitions after setup has finished.
    pub fn mark_registered(&mut self) {
        self.registered = true;
    }
}

impl GeyserEntityDefinition for CustomEntityDefinition {
    fn identifier(&self) -> &Identifier { &self.identifier }
    fn property_identifiers(&self) -> &[Identifier] { &self.property_identifiers }
    fn vanilla(&self) -> bool { false }
    fn registered(&self) -> bool { self.registered }
}

/// Construction failure for a custom definition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CustomEntityDefinitionError {
    VanillaNamespace(Identifier),
    InvalidIdentifier(crate::util::IdentifierError),
}

impl std::fmt::Display for CustomEntityDefinitionError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::VanillaNamespace(identifier) => write!(formatter, "custom entity identifiers cannot use the minecraft namespace: {identifier}"),
            Self::InvalidIdentifier(error) => error.fmt(formatter),
        }
    }
}

impl std::error::Error for CustomEntityDefinitionError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_definition_rejects_minecraft_namespace() {
        let error = CustomEntityDefinition::parse("minecraft:not_custom").unwrap_err();
        assert!(matches!(error, CustomEntityDefinitionError::VanillaNamespace(_)));
    }

    #[test]
    fn custom_definition_is_unregistered_until_registry_accepts_it() {
        let mut definition = CustomEntityDefinition::parse("example:beetle").unwrap();
        assert!(!definition.registered());
        definition.mark_registered();
        assert!(definition.registered());
    }
}
