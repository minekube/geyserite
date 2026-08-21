//! Lifecycle event for registering custom item v2 definitions.
//!
//! Ported from: org/geysermc/geyser/api/event/lifecycle/GeyserDefineCustomItemsEvent.java

use std::{collections::HashMap, sync::Arc};

use crate::{CustomItemDefinition, Identifier, NonVanillaCustomItemDefinition};
use crate::event::Event;

/// Registration service owned by the standalone item registry populator.
pub trait CustomItemDefinitionRegistrar: Send + Sync {
    fn definitions(&self) -> HashMap<Identifier, Vec<Arc<dyn CustomItemDefinition>>>;
    fn non_vanilla_definitions(&self) -> HashMap<Identifier, Vec<Arc<dyn NonVanillaCustomItemDefinition>>>;
    fn register(&self, identifier: Identifier, definition: Arc<dyn CustomItemDefinition>) -> Result<(), String>;
    fn register_non_vanilla(&self, definition: Arc<dyn NonVanillaCustomItemDefinition>) -> Result<(), String>;
}

/// Fired at startup after mappings files are read and before item registration
/// is frozen, allowing extensions to add v2 definitions.
pub struct GeyserDefineCustomItemsEvent {
    registrar: Arc<dyn CustomItemDefinitionRegistrar>,
}

impl GeyserDefineCustomItemsEvent {
    pub fn new(registrar: Arc<dyn CustomItemDefinitionRegistrar>) -> Self { Self { registrar } }
    pub fn custom_item_definitions(&self) -> HashMap<Identifier, Vec<Arc<dyn CustomItemDefinition>>> { self.registrar.definitions() }
    pub fn non_vanilla_custom_item_definitions(&self) -> HashMap<Identifier, Vec<Arc<dyn NonVanillaCustomItemDefinition>>> { self.registrar.non_vanilla_definitions() }
    pub fn register(&mut self, identifier: Identifier, definition: Arc<dyn CustomItemDefinition>) -> Result<(), String> { self.registrar.register(identifier, definition) }
    pub fn register_non_vanilla(&mut self, definition: Arc<dyn NonVanillaCustomItemDefinition>) -> Result<(), String> { self.registrar.register_non_vanilla(definition) }
}
impl Event for GeyserDefineCustomItemsEvent {}
