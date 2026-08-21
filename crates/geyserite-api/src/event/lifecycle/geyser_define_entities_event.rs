//! Lifecycle event for registering custom Bedrock entity definitions.
//!
//! Ported from: org/geysermc/geyser/api/event/lifecycle/GeyserDefineEntitiesEvent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/8f6a9d20b/api/src/main/java/org/geysermc/geyser/api/event/lifecycle/GeyserDefineEntitiesEvent.java

use std::sync::Arc;

use crate::Event;
use crate::{CustomEntityDefinition, GeyserEntityDefinition};

/// The registry exposed during the one-time entity-definition lifecycle phase.
pub trait EntityDefinitionRegistrar: Send + Sync {
    fn entities(&self) -> Vec<Arc<dyn GeyserEntityDefinition>>;
    fn custom_entities(&self) -> Vec<Arc<dyn GeyserEntityDefinition>>;
    fn register_custom(
        &self,
        definition: Arc<CustomEntityDefinition>,
    ) -> Result<Arc<dyn GeyserEntityDefinition>, String>;
}

/// Fired once before Bedrock sessions begin, allowing custom definitions to be
/// announced to every subsequently connected Bedrock client.
pub struct GeyserDefineEntitiesEvent {
    registrar: Arc<dyn EntityDefinitionRegistrar>,
}

impl GeyserDefineEntitiesEvent {
    pub fn new(registrar: Arc<dyn EntityDefinitionRegistrar>) -> Self {
        Self { registrar }
    }
    pub fn entities(&self) -> Vec<Arc<dyn GeyserEntityDefinition>> {
        self.registrar.entities()
    }
    pub fn custom_entities(&self) -> Vec<Arc<dyn GeyserEntityDefinition>> {
        self.registrar.custom_entities()
    }
    pub fn register(
        &mut self,
        definition: Arc<CustomEntityDefinition>,
    ) -> Result<Arc<dyn GeyserEntityDefinition>, String> {
        self.registrar.register_custom(definition)
    }
}

impl Event for GeyserDefineEntitiesEvent {}
