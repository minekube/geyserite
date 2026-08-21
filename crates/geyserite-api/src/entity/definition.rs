//! Public Bedrock and Java entity-definition abstractions.
//!
//! Ported from:
//! - org/geysermc/geyser/api/entity/definition/GeyserEntityDefinition.java
//! - org/geysermc/geyser/api/entity/definition/JavaEntityType.java
//! Link: https://github.com/GeyserMC/Geyser/tree/8f6a9d20b/api/src/main/java/org/geysermc/geyser/api/entity/definition

use crate::util::Identifier;

/// A Bedrock entity definition known to the connection's entity registry.
pub trait GeyserEntityDefinition: Send + Sync {
    /// The Bedrock resource-pack entity identifier.
    fn identifier(&self) -> &Identifier;

    /// The registered property identifiers for this entity definition.
    ///
    /// Rust's generic `GeyserEntityProperty<T>` cannot be held in one native
    /// homogeneous collection without erasing its value type. Definitions
    /// therefore expose the same stable identity that Java uses for property
    /// lookup; values remain typed at the `GeyserEntityProperty<T>` call site.
    fn property_identifiers(&self) -> &[Identifier];

    /// Whether this is a built-in Bedrock entity type.
    fn vanilla(&self) -> bool;

    /// Whether the definition was registered before the registry freeze.
    fn registered(&self) -> bool;
}

/// A Java Edition entity type and its default Bedrock presentation.
pub trait JavaEntityType: Send + Sync {
    fn identifier(&self) -> &Identifier;
    fn vanilla(&self) -> bool;
    fn width(&self) -> f32;
    fn height(&self) -> f32;

    fn is_identifier(&self, identifier: &Identifier) -> bool {
        self.identifier() == identifier
    }

    fn default_bedrock_definition(&self) -> Option<&dyn GeyserEntityDefinition>;
}
