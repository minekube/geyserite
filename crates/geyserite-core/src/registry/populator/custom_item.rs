//! Registration and selection storage for custom item v2 definitions.
//!
//! Ported from: org/geysermc/geyser/registry/populator/CustomItemRegistryPopulator.java

use std::{collections::{HashMap, HashSet}, path::Path, sync::Arc};

use geyserite_api::{
    event::lifecycle::CustomItemDefinitionRegistrar, CustomItemDefinition,
    GeyserDefineCustomItemsEvent, Identifier, ItemPredicateContext, NonVanillaCustomItemDefinition,
    PredicateStrategy,
};
use parking_lot::RwLock;

use crate::{event::GeyserEventBus, registry::mappings::{mappings_config_reader::MappingsConfigReader, MappingsType}};

/// A Bedrock runtime definition registered by the v2 custom-item pipeline.
#[derive(Clone)]
pub struct RegisteredCustomItem {
    pub java_identifier: Identifier,
    pub bedrock_identifier: Identifier,
    pub runtime_id: i32,
    pub definition: Arc<dyn CustomItemDefinition>,
}

/// Standalone registry populated from `custom_mappings` and lifecycle listeners.
#[derive(Default)]
pub struct CustomItemRegistry {
    definitions: RwLock<HashMap<Identifier, Vec<Arc<dyn CustomItemDefinition>>>>,
    non_vanilla: RwLock<HashMap<Identifier, Vec<Arc<dyn NonVanillaCustomItemDefinition>>>>,
    registered: RwLock<Vec<RegisteredCustomItem>>,
}

impl CustomItemRegistry {
    pub fn load_from_directory(self: &Arc<Self>, directory: &Path, event_bus: &GeyserEventBus, first_runtime_id: i32) {
        MappingsConfigReader::load_custom_mappings_from_directory(&MappingsType::items(), directory, &mut |identifier, definition| {
            let _ = self.register(identifier, definition);
        });
        let mut event = GeyserDefineCustomItemsEvent::new(self.clone());
        geyserite_api::EventBus::fire(event_bus, &mut event);
        self.freeze(first_runtime_id);
    }

    pub fn registered(&self) -> Vec<RegisteredCustomItem> { self.registered.read().clone() }
    pub fn definitions_for(&self, identifier: &Identifier) -> Vec<Arc<dyn CustomItemDefinition>> { self.definitions.read().get(identifier).cloned().unwrap_or_default() }

    /// Selects the first matching v2 definition in Java's priority/predicate
    /// order. Runtime IDs are assigned only after this definition set freezes.
    pub fn select_definition(&self, identifier: &Identifier, context: &dyn ItemPredicateContext) -> Option<Arc<dyn CustomItemDefinition>> {
        let mut definitions = self.definitions_for(identifier);
        definitions.sort_by(|left, right| right.priority().cmp(&left.priority()).then_with(|| right.predicates().len().cmp(&left.predicates().len())));
        definitions.into_iter().find(|definition| match definition.predicate_strategy() {
            PredicateStrategy::And => definition.predicates().iter().all(|predicate| predicate.test(context)),
            PredicateStrategy::Or => definition.predicates().iter().any(|predicate| predicate.test(context)),
        })
    }

    fn freeze(&self, first_runtime_id: i32) {
        let mut seen_bedrock = HashSet::new();
        let mut entries = Vec::new();
        let mut next = first_runtime_id;
        for (java_identifier, definitions) in self.definitions.read().iter() {
            for definition in definitions {
                if seen_bedrock.insert(definition.bedrock_identifier().clone()) {
                    entries.push(RegisteredCustomItem { java_identifier: java_identifier.clone(), bedrock_identifier: definition.bedrock_identifier().clone(), runtime_id: next, definition: definition.clone() });
                    next += 1;
                }
            }
        }
        *self.registered.write() = entries;
    }
}

impl CustomItemDefinitionRegistrar for CustomItemRegistry {
    fn definitions(&self) -> HashMap<Identifier, Vec<Arc<dyn CustomItemDefinition>>> { self.definitions.read().clone() }
    fn non_vanilla_definitions(&self) -> HashMap<Identifier, Vec<Arc<dyn NonVanillaCustomItemDefinition>>> { self.non_vanilla.read().clone() }
    fn register(&self, identifier: Identifier, definition: Arc<dyn CustomItemDefinition>) -> Result<(), String> {
        if identifier.is_vanilla() && definition.model().is_vanilla() && definition.predicates().is_empty() { return Err(format!("custom item {} overrides vanilla model without a predicate", definition.bedrock_identifier())); }
        let mut definitions = self.definitions.write();
        let entries = definitions.entry(identifier).or_default();
        if entries.iter().any(|existing| existing.bedrock_identifier() == definition.bedrock_identifier()) { return Err(format!("duplicate Bedrock custom item identifier {}", definition.bedrock_identifier())); }
        entries.push(definition); Ok(())
    }
    fn register_non_vanilla(&self, definition: Arc<dyn NonVanillaCustomItemDefinition>) -> Result<(), String> {
        if definition.identifier().is_vanilla() || definition.bedrock_identifier().is_vanilla() { return Err("non-vanilla custom items cannot use minecraft namespace".into()); }
        let mut definitions = self.non_vanilla.write();
        if definitions.contains_key(definition.identifier()) || definitions.values().flatten().any(|existing| existing.java_id() == definition.java_id()) { return Err(format!("duplicate non-vanilla custom item {}", definition.identifier())); }
        definitions.insert(definition.identifier().clone(), vec![definition]); Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    #[test]
    fn standalone_v2_file_becomes_registered_component_item() {
        let directory = tempfile::tempdir().unwrap();
        fs::write(directory.path().join("wand.json"), r#"{"format_version":2,"items":{"minecraft:stick":[{"name":"example:wand","model":"example:wand","predicate":{"type":"range_dispatch","property":"custom_model_data","threshold":1},"components":{"minecraft:max_stack_size":1,"minecraft:food":{"nutrition":4,"saturation":2.0}}}]}}"#).unwrap();
        let registry = Arc::new(CustomItemRegistry::default());
        registry.load_from_directory(directory.path(), &GeyserEventBus::new(), 5000);
        let entries = registry.registered();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].bedrock_identifier.to_string(), "example:wand");
        assert!(entries[0].definition.components().key_set().any(|id| id.to_string() == "minecraft:food"));
    }
}
