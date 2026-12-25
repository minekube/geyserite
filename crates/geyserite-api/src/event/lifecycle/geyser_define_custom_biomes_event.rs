//! Lets extensions define custom biomes
//!
//! Ported from: org/geysermc/geyser/api/event/lifecycle/GeyserDefineCustomBiomesEvent.java
//! Ported from: org/geysermc/geyser/api/biome/custom/CustomBiomeDefinitionRegisterException.java

use indexmap::IndexMap;
use thiserror::Error;

use crate::biome::custom::CustomBiomeDefinition;
use crate::{Event, Identifier};

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CustomBiomeDefinitionRegisterError {
    #[error("A custom biome is already registered for {0}")]
    JavaBiomeTaken(Identifier),
    #[error("A custom biome definition is already registered as {bedrock}, for {java}")]
    BedrockIdentifierTaken { bedrock: Identifier, java: Identifier },
}

/// Fired once when Geyser starts, unless `enable-custom-content` is off in the config.
///
/// Custom biomes are most useful for Java biomes that Bedrock doesn't have, for example those of
/// data packs or mods, but the look of vanilla biomes can be changed as well. A definition is only
/// used for players on a server that has the Java biome.
#[derive(Debug, Default)]
pub struct GeyserDefineCustomBiomesEvent {
    definitions: IndexMap<Identifier, CustomBiomeDefinition>,
}

impl GeyserDefineCustomBiomesEvent {
    /// What was registered so far, by the Java biome
    pub fn custom_biome_definitions(&self) -> &IndexMap<Identifier, CustomBiomeDefinition> {
        &self.definitions
    }

    /// Registers a definition for a Java biome. Each needs its own Java biome and its own Bedrock
    /// identifier.
    pub fn register(
        &mut self,
        java_identifier: Identifier,
        definition: CustomBiomeDefinition,
    ) -> Result<(), CustomBiomeDefinitionRegisterError> {
        if self.definitions.contains_key(&java_identifier) {
            return Err(CustomBiomeDefinitionRegisterError::JavaBiomeTaken(java_identifier));
        }
        let bedrock = definition.bedrock_identifier();
        let mut others = self.definitions.iter();
        if let Some((java, _)) = others.find(|(_, other)| other.bedrock_identifier() == bedrock) {
            return Err(CustomBiomeDefinitionRegisterError::BedrockIdentifierTaken {
                bedrock: bedrock.clone(),
                java: java.clone(),
            });
        }
        self.definitions.insert(java_identifier, definition);
        Ok(())
    }

    /// Everything that was registered, once nobody can add more
    pub fn into_definitions(self) -> IndexMap<Identifier, CustomBiomeDefinition> {
        self.definitions
    }
}

impl Event for GeyserDefineCustomBiomesEvent {}
