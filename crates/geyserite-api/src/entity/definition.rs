//! Public Bedrock and Java entity-definition abstractions.
//!
//! Ported from:
//! - org/geysermc/geyser/api/entity/definition/GeyserEntityDefinition.java
//! - org/geysermc/geyser/api/entity/definition/JavaEntityType.java
//!
//! Link: https://github.com/GeyserMC/Geyser/tree/8f6a9d20b/api/src/main/java/org/geysermc/geyser/api/entity/definition

use std::sync::Arc;

use once_cell::sync::Lazy;
use parking_lot::RwLock;

use crate::{
    entity::{
        custom::{CustomEntityDefinition, CustomEntityDefinitionError},
        property::EntityPropertyDescriptor,
    },
    util::Identifier,
};

/// A Bedrock entity definition known to the connection's entity registry.
pub trait GeyserEntityDefinition: Send + Sync {
    /// The Bedrock resource-pack entity identifier.
    fn identifier(&self) -> &Identifier;

    /// Complete registered property definitions for this entity.
    ///
    /// Java keeps heterogeneous `GeyserEntityProperty<?>` objects in one list.
    /// [`EntityPropertyDescriptor`] is the object-safe Rust equivalent and
    /// retains each property's default, range, and enum domain.
    /// All entities with this definition share the list.
    fn properties(&self) -> Arc<[EntityPropertyDescriptor]>;

    /// Whether this is a built-in Bedrock entity type.
    fn vanilla(&self) -> bool;

    /// Whether the definition was registered before the registry freeze.
    fn registered(&self) -> bool;
}

/// Provider behind Java's `GeyserEntityDefinition.of` and
/// `CustomEntityDefinition.of` create-or-retrieve operations.
pub trait EntityDefinitionProvider: Send + Sync {
    fn definition(&self, identifier: &Identifier) -> Arc<dyn GeyserEntityDefinition>;
    fn custom_definition(
        &self,
        identifier: &Identifier,
    ) -> Result<Arc<CustomEntityDefinition>, CustomEntityDefinitionError>;
}

pub(crate) static ENTITY_DEFINITION_PROVIDER: Lazy<
    RwLock<Option<Arc<dyn EntityDefinitionProvider>>>,
> = Lazy::new(|| RwLock::new(None));

/// Installs the standalone core's definition provider before extensions begin
/// registering entity definitions.
pub fn install_entity_definition_provider(provider: Arc<dyn EntityDefinitionProvider>) {
    *ENTITY_DEFINITION_PROVIDER.write() = Some(provider);
}

pub fn entity_definition_of(identifier: &Identifier) -> Option<Arc<dyn GeyserEntityDefinition>> {
    ENTITY_DEFINITION_PROVIDER
        .read()
        .as_ref()
        .map(|provider| provider.definition(identifier))
}

/// A type of entity on Java, and what it is on Bedrock by default
pub trait JavaEntityType: Send + Sync {
    /// The identifier on Java, like `minecraft:pig`
    fn identifier(&self) -> &Identifier;

    fn vanilla(&self) -> bool;

    /// The width without a special pose
    fn width(&self) -> f32;

    /// The height without a special pose
    fn height(&self) -> f32;

    fn is_identifier(&self, identifier: &Identifier) -> bool {
        self.identifier() == identifier
    }

    fn default_bedrock_definition(&self) -> Option<Arc<dyn GeyserEntityDefinition>>;
}
