//! Lifecycle event for registering custom item v2 definitions.
//!
//! Ported from: org/geysermc/geyser/api/event/lifecycle/GeyserDefineCustomItemsEvent.java

use std::{collections::HashMap, sync::Arc};

use crate::event::Event;
use crate::{
    CustomItemData, CustomItemDefinition, Identifier, NonVanillaCustomItemData, NonVanillaCustomItemDefinition,
};

/// Registration service owned by the standalone item registry populator.
pub trait CustomItemDefinitionRegistrar: Send + Sync {
    fn definitions(&self) -> HashMap<Identifier, Vec<Arc<dyn CustomItemDefinition>>>;
    fn non_vanilla_definitions(&self) -> HashMap<Identifier, Vec<Arc<dyn NonVanillaCustomItemDefinition>>>;
    fn register(&self, identifier: Identifier, definition: Arc<dyn CustomItemDefinition>) -> Result<(), String>;
    fn register_non_vanilla(&self, definition: Arc<dyn NonVanillaCustomItemDefinition>) -> Result<(), String>;
    fn register_old(&self, identifier: &str, item: Arc<dyn CustomItemData>) -> Result<(), String>;
    fn register_old_non_vanilla(&self, item: Arc<dyn NonVanillaCustomItemData>) -> Result<(), String>;
    /// The items of [`register_old`](Self::register_old)
    fn old_items(&self) -> HashMap<String, Vec<Arc<dyn CustomItemData>>>;
    /// The items of [`register_old_non_vanilla`](Self::register_old_non_vanilla)
    fn old_non_vanilla_items(&self) -> Vec<Arc<dyn NonVanillaCustomItemData>>;
}

/// Fired at startup after mappings files are read and before item registration
/// is frozen, allowing extensions to add v2 definitions.
pub struct GeyserDefineCustomItemsEvent {
    registrar: Arc<dyn CustomItemDefinitionRegistrar>,
}

impl GeyserDefineCustomItemsEvent {
    pub fn new(registrar: Arc<dyn CustomItemDefinitionRegistrar>) -> Self {
        Self { registrar }
    }
    pub fn custom_item_definitions(&self) -> HashMap<Identifier, Vec<Arc<dyn CustomItemDefinition>>> {
        self.registrar.definitions()
    }
    pub fn non_vanilla_custom_item_definitions(
        &self,
    ) -> HashMap<Identifier, Vec<Arc<dyn NonVanillaCustomItemDefinition>>> {
        self.registrar.non_vanilla_definitions()
    }
    pub fn register(
        &mut self,
        identifier: Identifier,
        definition: Arc<dyn CustomItemDefinition>,
    ) -> Result<(), String> {
        self.registrar.register(identifier, definition)
    }
    pub fn register_non_vanilla(&mut self, definition: Arc<dyn NonVanillaCustomItemDefinition>) -> Result<(), String> {
        self.registrar.register_non_vanilla(definition)
    }

    /// Registers an item of the old API, which is converted to a definition.
    #[deprecated = "use register"]
    pub fn register_old(&mut self, identifier: &str, item: Arc<dyn CustomItemData>) -> Result<(), String> {
        self.registrar.register_old(identifier, item)
    }

    /// Registers an item of a mod with the old API, which is converted to a definition.
    #[deprecated = "use register_non_vanilla"]
    pub fn register_old_non_vanilla(&mut self, item: Arc<dyn NonVanillaCustomItemData>) -> Result<(), String> {
        self.registrar.register_old_non_vanilla(item)
    }

    /// Only the items of [`register_old`](Self::register_old), by the Java item as it was given there
    #[deprecated = "use custom_item_definitions"]
    pub fn existing_custom_items(&self) -> HashMap<String, Vec<Arc<dyn CustomItemData>>> {
        self.registrar.old_items()
    }

    /// Only the items of [`register_old_non_vanilla`](Self::register_old_non_vanilla)
    #[deprecated = "use non_vanilla_custom_item_definitions"]
    pub fn existing_non_vanilla_custom_items(&self) -> Vec<Arc<dyn NonVanillaCustomItemData>> {
        self.registrar.old_non_vanilla_items()
    }
}
impl Event for GeyserDefineCustomItemsEvent {}
