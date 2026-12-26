//! The custom items of the mappings files and extensions
//!
//! Ported from: org/geysermc/geyser/registry/populator/CustomItemRegistryPopulator.java
//! Ported from: org/geysermc/geyser/api/item/custom/v2/CustomItemDefinitionRegisterException.java
//! Ported from: org/geysermc/geyser/event/type/GeyserDefineCustomItemsEventImpl.java

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use geyserite_api::event::lifecycle::CustomItemDefinitionRegistrar;
use geyserite_api::{
    CustomItemData, CustomItemDefinition, CustomItemDefinitionBuilder, GeyserDefineCustomItemsEvent,
    Identifier, NonVanillaCustomItemData, NonVanillaCustomItemDefinition,
    NonVanillaCustomItemDefinitionBuilder,
};
use parking_lot::RwLock;

use super::item_id_order::JAVA_ITEM_ID_ORDER;
use crate::event::GeyserEventBus;
use crate::item::{geyser_custom_item_data, geyser_non_vanilla_custom_item_data};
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
    /// What extensions registered with the old API. The definitions above have these items, too.
    old: RwLock<HashMap<String, Vec<Arc<dyn CustomItemData>>>>,
    old_non_vanilla: RwLock<Vec<Arc<dyn NonVanillaCustomItemData>>>,
}

impl CustomItemRegistry {
    /// Reads the mappings files and lets extensions add theirs
    pub fn load(self: &Arc<Self>, custom_mappings: &Path, event_bus: &GeyserEventBus) {
        let mut consumer = |identifier, definition| {
            if let Err(error) = self.register(identifier, definition) {
                tracing::error!("{error}");
            }
            Ok(())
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
        if usize::try_from(java_id).map_or(true, |id| id < JAVA_ITEM_ID_ORDER.len()) {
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

    fn register_old(&self, identifier: &str, item: Arc<dyn CustomItemData>) -> Result<(), String> {
        let java_item = Identifier::parse(identifier).map_err(|error| error.to_string())?;
        let definition = geyser_custom_item_data::to_definition(item.as_ref(), java_item.clone())?;
        let definition = Box::new(definition).build().map_err(|error| error.to_string())?;
        self.register(java_item, definition)?;
        self.old.write().entry(identifier.to_string()).or_default().push(item);
        Ok(())
    }

    fn register_old_non_vanilla(&self, item: Arc<dyn NonVanillaCustomItemData>) -> Result<(), String> {
        let definition = geyser_non_vanilla_custom_item_data::to_definition(item.as_ref())?;
        let definition =
            Box::new(definition).build_non_vanilla().map_err(|error| error.to_string())?;
        self.register_non_vanilla(definition)?;
        self.old_non_vanilla.write().push(item);
        Ok(())
    }

    fn old_items(&self) -> HashMap<String, Vec<Arc<dyn CustomItemData>>> {
        self.old.read().clone()
    }

    fn old_non_vanilla_items(&self) -> Vec<Arc<dyn NonVanillaCustomItemData>> {
        self.old_non_vanilla.read().clone()
    }
}

#[cfg(test)]
mod tests {
    use geyserite_api::{ItemConditionPredicate, ItemPredicateRef};

    use super::*;
    use crate::item::custom_v2::GeyserCustomItemDefinitionBuilder;
    use crate::item::{
        GeyserCustomItemData, GeyserCustomItemOptions, GeyserFlagPredicate,
        GeyserNonVanillaCustomItemData,
    };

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

    #[test]
    #[expect(deprecated, reason = "it still has to work")]
    fn items_of_the_old_api_become_definitions() {
        let registry = Arc::new(CustomItemRegistry::default());
        let mut event = GeyserDefineCustomItemsEvent::new(registry.clone());

        let wand = || {
            let mut wand = GeyserCustomItemData::builder();
            wand.name("Wand".to_string());
            wand.custom_item_options(Box::new(
                GeyserCustomItemOptions::builder().custom_model_data(3).build(),
            ));
            Arc::new(wand.build().unwrap())
        };
        event.register_old("stick", wand()).unwrap();
        // The definition is the same one again
        assert!(event.register_old("minecraft:stick", wand()).is_err());
        assert!(event.register_old("minecraft:wand", wand()).is_err());

        let existing = event.existing_custom_items();
        assert_eq!((existing.len(), existing["stick"][0].name()), (1, "Wand"));
        let stick = Identifier::minecraft("stick").unwrap();
        let definitions = event.custom_item_definitions();
        let [definition] = definitions[&stick].as_slice() else { panic!("one definition") };
        assert_eq!(definition.bedrock_identifier().to_string(), "geyser_custom:wand");
        assert_eq!(definition.predicates().len(), 1);

        let coin = |java_id| {
            let mut coin = GeyserNonVanillaCustomItemData::builder();
            coin.name("coin".to_string()).identifier("mymod:coin".to_string()).java_id(java_id);
            Arc::new(coin.build().unwrap())
        };
        assert!(event.register_old_non_vanilla(coin(-5)).is_err());
        assert!(event.register_old_non_vanilla(coin(1)).is_err());
        event.register_old_non_vanilla(coin(7000)).unwrap();
        assert!(event.register_old_non_vanilla(coin(7000)).is_err());
        assert_eq!(event.existing_non_vanilla_custom_items().len(), 1);
        let coin = Identifier::parse("mymod:coin").unwrap();
        assert_eq!(event.non_vanilla_custom_item_definitions()[&coin][0].java_id(), 7000);
        assert_eq!(registry.count(), 2);
    }
}
