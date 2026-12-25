//! The custom items of the mappings files and extensions
//!
//! Ported from: org/geysermc/geyser/registry/populator/CustomItemRegistryPopulator.java
//! Ported from: org/geysermc/geyser/api/item/custom/v2/CustomItemDefinitionRegisterException.java

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use geyserite_api::event::lifecycle::CustomItemDefinitionRegistrar;
use geyserite_api::{
    CustomItemDefinition, GeyserDefineCustomItemsEvent, Identifier, NonVanillaCustomItemDefinition,
};
use parking_lot::RwLock;

use super::item_id_order::JAVA_ITEM_ID_ORDER;
use crate::event::GeyserEventBus;
use crate::registry::mappings::built_in_mappings::BuiltInMappings;
use crate::registry::mappings::mappings_config_reader::MappingsConfigReader;
use crate::registry::mappings::MappingsType;

type Definitions = HashMap<Identifier, Vec<Arc<dyn CustomItemDefinition>>>;

/// The same for all Bedrock versions, which have the ids of the items in their `ItemMappings`
#[derive(Default)]
pub struct CustomItemRegistry {
    /// By the Java item they are shown for, in the order they were registered
    definitions: RwLock<Definitions>,
    non_vanilla: RwLock<HashMap<Identifier, Vec<Arc<dyn NonVanillaCustomItemDefinition>>>>,
}

impl CustomItemRegistry {
    /// Reads the mappings files and lets extensions add theirs
    pub fn load(self: &Arc<Self>, custom_mappings: &Path, event_bus: &GeyserEventBus) {
        let mut consumer = |identifier, definition| {
            if let Err(error) = self.register(identifier, definition) {
                tracing::error!("{error}");
            }
        };
        MappingsConfigReader::load_custom_mappings_from_directory(
            &MappingsType::items(),
            custom_mappings,
            &mut consumer,
        );
        let mut event = GeyserDefineCustomItemsEvent::new(self.clone());
        geyserite_api::EventBus::fire(event_bus, &mut event);

        let count = self.count();
        if count > 0 {
            tracing::info!("Registered {count} custom items");
        }
    }

    pub fn count(&self) -> usize {
        self.definitions.read().values().map(Vec::len).sum::<usize>() + self.non_vanilla.read().len()
    }
}

/// Ported from: `CustomItemRegistryPopulator.validateVanillaOverride`
fn validate(
    java_item: &Identifier,
    item: &dyn CustomItemDefinition,
    registered: &Definitions,
) -> Result<(), String> {
    if !JAVA_ITEM_ID_ORDER.contains(&java_item.to_string().as_str()) {
        return Err(format!("unknown Java item {java_item}"));
    }
    let identifier = item.bedrock_identifier();
    if identifier.is_vanilla() {
        return Err("custom item bedrock identifier namespace can't be minecraft".to_string());
    }
    let has_no_condition = item.model() == java_item && item.predicates().is_empty();
    if has_no_condition && !BuiltInMappings::is_registering() {
        tracing::warn!(
            "Custom item {identifier} overrides the vanilla item model {java_item} without \
             additional predicates!"
        );
    }
    if registered.values().flatten().any(|existing| existing.bedrock_identifier() == identifier) {
        return Err("conflicts with another custom item definition with the same bedrock identifier"
            .to_string());
    }
    for existing in registered.get(java_item).into_iter().flatten() {
        validate_predicates(existing.as_ref(), item).map_err(|error| {
            let existing = existing.bedrock_identifier();
            format!("conflicts with custom item definition (bedrock identifier={existing}): {error}")
        })?;
    }
    Ok(())
}

/// Fails if the new item would never be shown, because it has the same conditions
///
/// Ported from: `CustomItemRegistryPopulator.checkPredicate`
fn validate_predicates(
    existing: &dyn CustomItemDefinition,
    new: &dyn CustomItemDefinition,
) -> Result<(), &'static str> {
    if existing.model() != new.model() {
        return Ok(());
    }
    let (existing, new) = (existing.predicates(), new.predicates());
    if existing.is_empty() && new.is_empty() {
        return Err("both entries don't have predicates, one must have a predicate");
    }
    let is_new = |predicate| {
        !new.iter().any(|new| Arc::ptr_eq(new, predicate) || new.is_equal(predicate.as_ref()))
    };
    if existing.len() == new.len() && !existing.iter().any(is_new) {
        return Err("both entries have the same predicates");
    }
    Ok(())
}

impl CustomItemDefinitionRegistrar for CustomItemRegistry {
    fn definitions(&self) -> HashMap<Identifier, Vec<Arc<dyn CustomItemDefinition>>> {
        self.definitions.read().clone()
    }

    fn non_vanilla_definitions(
        &self,
    ) -> HashMap<Identifier, Vec<Arc<dyn NonVanillaCustomItemDefinition>>> {
        self.non_vanilla.read().clone()
    }

    fn register(
        &self,
        identifier: Identifier,
        definition: Arc<dyn CustomItemDefinition>,
    ) -> Result<(), String> {
        let mut definitions = self.definitions.write();
        validate(&identifier, definition.as_ref(), &definitions).map_err(|error| {
            let identifier = definition.bedrock_identifier();
            format!(
                "Not registering custom item definition (bedrock identifier={identifier}): {error}"
            )
        })?;
        definitions.entry(identifier).or_default().push(definition);
        Ok(())
    }

    fn register_non_vanilla(
        &self,
        definition: Arc<dyn NonVanillaCustomItemDefinition>,
    ) -> Result<(), String> {
        let (identifier, java_id) = (definition.identifier(), definition.java_id());
        let item = format!("on-vanilla custom item definition (identifier={identifier}");
        if identifier.is_vanilla() {
            return Err(format!(
                "N{item}) is attempting to masquerade as a vanilla Minecraft item!"
            ));
        }
        if definition.bedrock_identifier().is_vanilla() {
            return Err(format!("N{item})' bedrock identifier's namespace is minecraft!"));
        }
        if usize::try_from(java_id).is_ok_and(|id| id < JAVA_ITEM_ID_ORDER.len()) {
            return Err(format!(
                "N{item}) is attempting to overwrite a vanilla Minecraft item! (item network ID \
                 taken)"
            ));
        }
        let mut definitions = self.non_vanilla.write();
        let is_registered = definitions
            .values()
            .flatten()
            .any(|existing| existing.identifier() == identifier || existing.java_id() == java_id);
        if is_registered {
            return Err(format!("A n{item}, network ID={java_id}) is already registered!"));
        }
        definitions.insert(identifier.clone(), vec![definition]);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use geyserite_api::{CustomItemDefinitionBuilder, ItemConditionPredicate, ItemPredicateRef};

    use super::*;
    use crate::item::custom_v2::GeyserCustomItemDefinitionBuilder;
    use crate::item::GeyserFlagPredicate;

    fn definition(
        identifier: &str,
        model: &str,
        predicates: Vec<ItemPredicateRef>,
    ) -> Arc<dyn CustomItemDefinition> {
        let parse = |identifier| Identifier::parse(identifier).unwrap();
        let mut builder = GeyserCustomItemDefinitionBuilder::new(parse(identifier), parse(model));
        for predicate in predicates {
            builder.predicate(predicate);
        }
        Box::new(builder).build().unwrap()
    }

    #[test]
    fn owners_are_told_what_is_wrong_with_their_items() {
        let registry = CustomItemRegistry::default();
        let register = |java_item: &str, identifier: &str, model: &str, predicates| {
            let java_item = Identifier::parse(java_item).unwrap();
            let error =
                registry.register(java_item, definition(identifier, model, predicates)).err()?;
            let start = format!(
                "Not registering custom item definition (bedrock identifier={identifier}): "
            );
            Some(error.strip_prefix(&start).unwrap().to_string())
        };
        let error = |error: &str| Some(error.to_string());
        let unbreakable = || Arc::new(ItemConditionPredicate::Unbreakable) as ItemPredicateRef;
        let flag =
            |index| Arc::new(GeyserFlagPredicate { index, negated: false }) as ItemPredicateRef;
        const STICK: &str = "minecraft:stick";

        let unknown = register("minecraft:wand", "a:wand", "a:wand", vec![]);
        assert_eq!(unknown, error("unknown Java item minecraft:wand"));
        let vanilla = register(STICK, "minecraft:wand", "a:wand", vec![]);
        assert_eq!(
            vanilla,
            error("custom item bedrock identifier namespace can't be minecraft")
        );

        assert_eq!(register(STICK, "a:wand", "a:wand", vec![]), None);
        assert_eq!(
            register("minecraft:bow", "a:wand", "a:other", vec![]),
            error("conflicts with another custom item definition with the same bedrock identifier")
        );
        assert_eq!(
            register(STICK, "a:wand_2", "a:wand", vec![]),
            error(
                "conflicts with custom item definition (bedrock identifier=a:wand): both entries \
                 don't have predicates, one must have a predicate"
            )
        );
        assert_eq!(register("minecraft:bow", "a:bow", "a:wand", vec![]), None);
        assert_eq!(register(STICK, "a:one", "a:wand", vec![unbreakable()]), None);
        assert_eq!(register(STICK, "a:two", "a:wand", vec![unbreakable(), flag(1)]), None);
        assert_eq!(register(STICK, "a:three", "a:wand", vec![unbreakable(), flag(2)]), None);
        assert_eq!(
            register(STICK, "a:four", "a:wand", vec![flag(1), unbreakable()]),
            error(
                "conflicts with custom item definition (bedrock identifier=a:two): both entries \
                 have the same predicates"
            )
        );
        assert_eq!(registry.count(), 5);
    }
}
