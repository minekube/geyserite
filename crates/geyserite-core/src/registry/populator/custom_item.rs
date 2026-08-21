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

use crate::{
    event::GeyserEventBus,
    registry::{mappings::{mappings_config_reader::MappingsConfigReader, MappingsType}, DEFAULT_BEDROCK_PROTOCOL},
};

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
    registered: RwLock<HashMap<i32, Vec<RegisteredCustomItem>>>,
}

impl CustomItemRegistry {
    pub fn load_from_directory(self: &Arc<Self>, directory: &Path, event_bus: &GeyserEventBus, first_runtime_id: i32) {
        MappingsConfigReader::load_custom_mappings_from_directory(&MappingsType::items(), directory, &mut |identifier, definition| {
            let _ = self.register(identifier, definition);
        });
        let mut event = GeyserDefineCustomItemsEvent::new(self.clone());
        geyserite_api::EventBus::fire(event_bus, &mut event);
        self.freeze_for_protocol(DEFAULT_BEDROCK_PROTOCOL, first_runtime_id);
    }

    /// Loads standalone mappings and fires the lifecycle event. Runtime IDs are deliberately
    /// assigned later, once every Bedrock item palette has determined its own next free ID.
    pub fn load(self: &Arc<Self>, event_bus: &GeyserEventBus) {
        MappingsConfigReader::load_custom_mappings_from_json(&MappingsType::items(), &mut |identifier, definition| {
            let _ = self.register(identifier, definition);
        });
        let mut event = GeyserDefineCustomItemsEvent::new(self.clone());
        geyserite_api::EventBus::fire(event_bus, &mut event);
    }

    pub fn registered(&self) -> Vec<RegisteredCustomItem> { self.registered_for_protocol(DEFAULT_BEDROCK_PROTOCOL) }
    pub fn registered_for_protocol(&self, protocol_version: i32) -> Vec<RegisteredCustomItem> { self.registered.read().get(&protocol_version).cloned().unwrap_or_default() }
    pub fn definitions_for(&self, identifier: &Identifier) -> Vec<Arc<dyn CustomItemDefinition>> { self.definitions.read().get(identifier).cloned().unwrap_or_default() }

    /// Selects the first matching v2 definition in Java's priority/predicate
    /// order. Runtime IDs are assigned only after this definition set freezes.
    pub fn select_definition(&self, identifier: &Identifier, context: &dyn ItemPredicateContext) -> Option<Arc<dyn CustomItemDefinition>> {
        self.select_definition_for_model(identifier, None, context)
    }

    /// Mirrors Java's `allCustomItems.get(itemModel)` lookup before predicate evaluation.
    pub fn select_definition_for_model(&self, identifier: &Identifier, model: Option<&Identifier>, context: &dyn ItemPredicateContext) -> Option<Arc<dyn CustomItemDefinition>> {
        let mut definitions = self.definitions_for(identifier);
        if let Some(model) = model {
            definitions.retain(|definition| definition.model() == model);
        }
        definitions.sort_by(|left, right| right.priority().cmp(&left.priority()).then_with(|| right.predicates().len().cmp(&left.predicates().len())));
        definitions.into_iter().find(|definition| match definition.predicate_strategy() {
            PredicateStrategy::And => definition.predicates().iter().all(|predicate| predicate.test(context)),
            PredicateStrategy::Or => definition.predicates().iter().any(|predicate| predicate.test(context)),
        })
    }

    /// Assigns protocol-local runtime IDs after a palette has loaded its vanilla definitions.
    pub fn freeze_for_protocol(&self, protocol_version: i32, first_runtime_id: i32) {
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
        self.registered.write().insert(protocol_version, entries);
    }

    pub fn runtime_id_for(&self, protocol_version: i32, definition: &Arc<dyn CustomItemDefinition>) -> Option<i32> {
        self.registered_for_protocol(protocol_version).into_iter().find_map(|registered| Arc::ptr_eq(&registered.definition, definition).then_some(registered.runtime_id))
    }

    /// Creates the mandatory data-driven definition root. Java's component converter appends
    /// `item_properties` and `components` beneath this same root for each API component.
    pub fn bedrock_component_data(registered: &RegisteredCustomItem) -> Vec<u8> {
        let mut root = valence_nbt::Compound::new();
        root.insert("name", registered.bedrock_identifier.to_string());
        root.insert("id", registered.runtime_id);
        crate::registry::populator::BlockRegistryPopulator::serialize_network_compound(&root)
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

    struct Context;
    impl geyserite_api::MinecraftPredicateContext for Context {
        fn dimension(&self) -> &Identifier { panic!("definition has no dimension predicate") }
    }
    impl ItemPredicateContext for Context {
        fn count(&self) -> i32 { 1 }
        fn max_stack_size(&self) -> i32 { 64 }
        fn damage(&self) -> i32 { 0 }
        fn max_damage(&self) -> i32 { 0 }
        fn has_fishing_rod_cast(&self) -> bool { false }
        fn unbreakable(&self) -> bool { false }
        fn bundle_fullness(&self) -> f32 { 0.0 }
        fn trim_material(&self) -> Option<&Identifier> { None }
        fn charged_projectiles(&self) -> &[geyserite_api::ChargedProjectile] { &[] }
        fn components(&self) -> &[Identifier] { &[] }
        fn custom_model_data_flag(&self, _: usize) -> bool { false }
        fn custom_model_data_string(&self, _: usize) -> Option<&str> { None }
        fn custom_model_data_float(&self, _: usize) -> f32 { 0.0 }
    }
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

    #[test]
    fn definitions_have_protocol_local_runtime_ids_and_model_lookup() {
        let directory = tempfile::tempdir().unwrap();
        fs::write(directory.path().join("wand.json"), r#"{"format_version":2,"items":{"minecraft:stick":[{"name":"example:wand","model":"example:wand"}]}}"#).unwrap();
        let registry = Arc::new(CustomItemRegistry::default());
        registry.load_from_directory(directory.path(), &GeyserEventBus::new(), 5000);
        registry.freeze_for_protocol(924, 7000);
        assert_eq!(registry.registered_for_protocol(DEFAULT_BEDROCK_PROTOCOL)[0].runtime_id, 5000);
        assert_eq!(registry.registered_for_protocol(924)[0].runtime_id, 7000);

        let java = Identifier::parse("minecraft:stick").unwrap();
        let model = Identifier::parse("example:wand").unwrap();
        assert!(registry.select_definition_for_model(&java, Some(&model), &Context).is_some());
        assert!(registry.select_definition_for_model(&java, Some(&Identifier::parse("example:other").unwrap()), &Context).is_none());
    }
}
