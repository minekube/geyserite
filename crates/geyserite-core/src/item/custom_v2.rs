//! Standalone-core implementations of the custom item v2 API.
//!
//! Ported from:
//! - org/geysermc/geyser/item/custom/GeyserCustomItemDefinition.java
//! - org/geysermc/geyser/item/custom/GeyserCustomItemBedrockOptions.java
//! - org/geysermc/geyser/item/custom/GeyserNonVanillaCustomItemDefinition.java

use std::{collections::HashSet, sync::Arc};

use geyserite_api::{CreativeCategory, Identifier, ItemPredicateRef, PredicateStrategy};
use geyserite_api::item::custom::v2::{
    component::{ComponentValue, ItemDataComponent, ItemDataComponentMap}, CustomItemBedrockOptions,
    CustomItemBedrockOptionsBuilder, CustomItemDefinition, CustomItemDefinitionBuilder,
    CustomItemDefinitionError, CustomItemDefinitionProvider, NonVanillaCustomItemDefinition,
    NonVanillaCustomItemDefinitionBuilder, OldCustomItem,
};

#[derive(Debug)]
pub struct GeyserCustomItemBedrockOptions {
    icon: Option<String>, allow_offhand: bool, display_handheld: bool, protection_value: i32,
    creative_category: CreativeCategory, creative_group: Option<String>, tags: HashSet<Identifier>,
}
impl CustomItemBedrockOptions for GeyserCustomItemBedrockOptions {
    fn icon(&self) -> Option<&str> { self.icon.as_deref() }
    fn allow_offhand(&self) -> bool { self.allow_offhand }
    fn display_handheld(&self) -> bool { self.display_handheld }
    fn protection_value(&self) -> i32 { self.protection_value.max(0) }
    fn explicit_protection_value(&self) -> Option<i32> {
        (self.protection_value != -1).then_some(self.protection_value)
    }
    fn creative_category(&self) -> CreativeCategory { self.creative_category }
    fn creative_group(&self) -> Option<&str> { self.creative_group.as_deref() }
    fn tags(&self) -> &HashSet<Identifier> { &self.tags }
}

#[derive(Default)] pub struct GeyserCustomItemBedrockOptionsBuilder {
    icon: Option<String>, allow_offhand: Option<bool>, display_handheld: bool, protection_value: Option<i32>,
    creative_category: Option<CreativeCategory>, creative_group: Option<String>, tags: HashSet<Identifier>,
}
impl CustomItemBedrockOptionsBuilder for GeyserCustomItemBedrockOptionsBuilder {
    fn icon(&mut self, value: Option<String>) -> &mut dyn CustomItemBedrockOptionsBuilder { self.icon = value; self }
    fn allow_offhand(&mut self, value: bool) -> &mut dyn CustomItemBedrockOptionsBuilder { self.allow_offhand = Some(value); self }
    fn display_handheld(&mut self, value: bool) -> &mut dyn CustomItemBedrockOptionsBuilder { self.display_handheld = value; self }
    fn protection_value(&mut self, value: i32) -> &mut dyn CustomItemBedrockOptionsBuilder { self.protection_value = Some(value); self }
    fn creative_category(&mut self, value: CreativeCategory) -> &mut dyn CustomItemBedrockOptionsBuilder { self.creative_category = Some(value); self }
    fn creative_group(&mut self, value: Option<String>) -> &mut dyn CustomItemBedrockOptionsBuilder { self.creative_group = value; self }
    fn tag(&mut self, tag: Identifier) -> Result<&mut dyn CustomItemBedrockOptionsBuilder, String> { self.tags.insert(tag); Ok(self) }
    fn tags(&mut self, tags: Option<HashSet<Identifier>>) -> &mut dyn CustomItemBedrockOptionsBuilder { self.tags = tags.unwrap_or_default(); self }
    fn build(self: Box<Self>) -> Arc<dyn CustomItemBedrockOptions> {
        Arc::new(GeyserCustomItemBedrockOptions { icon: self.icon, allow_offhand: self.allow_offhand.unwrap_or(true), display_handheld: self.display_handheld, protection_value: self.protection_value.unwrap_or(-1), creative_category: self.creative_category.unwrap_or(CreativeCategory::None), creative_group: self.creative_group, tags: self.tags })
    }
}

pub struct GeyserCustomItemDefinition {
    bedrock_identifier: Identifier, display_name: String, model: Identifier, icon: String,
    predicates: Vec<ItemPredicateRef>, predicate_strategy: PredicateStrategy, priority: i32,
    bedrock_options: Arc<dyn CustomItemBedrockOptions>, components: ItemDataComponentMap,
    removed_components: Vec<Identifier>,
    old_item: Option<OldCustomItem>,
}
impl CustomItemDefinition for GeyserCustomItemDefinition {
    fn bedrock_identifier(&self) -> &Identifier { &self.bedrock_identifier }
    fn display_name(&self) -> &str { &self.display_name }
    fn model(&self) -> &Identifier { &self.model }
    fn icon(&self) -> String { self.icon.clone() }
    fn predicates(&self) -> &[ItemPredicateRef] { &self.predicates }
    fn predicate_strategy(&self) -> PredicateStrategy { self.predicate_strategy }
    fn priority(&self) -> i32 { self.priority }
    fn bedrock_options(&self) -> &dyn CustomItemBedrockOptions { self.bedrock_options.as_ref() }
    fn components(&self) -> &ItemDataComponentMap { &self.components }
    fn removed_components(&self) -> &[Identifier] { &self.removed_components }
    fn old_item(&self) -> Option<&OldCustomItem> { self.old_item.as_ref() }
}

pub struct GeyserCustomItemDefinitionBuilder {
    bedrock_identifier: Identifier, model: Identifier, display_name: String, predicates: Vec<ItemPredicateRef>,
    components: ItemDataComponentMap, removed_components: Vec<Identifier>, priority: i32,
    bedrock_options: Arc<dyn CustomItemBedrockOptions>, predicate_strategy: PredicateStrategy,
    old_item: Option<OldCustomItem>,
}
impl GeyserCustomItemDefinitionBuilder {
    pub fn new(bedrock_identifier: Identifier, model: Identifier) -> Self {
        let display_name = bedrock_identifier.to_string();
        Self { bedrock_identifier, model, display_name, predicates: Vec::new(), components: ItemDataComponentMap::new(), removed_components: Vec::new(), priority: 0, bedrock_options: Box::new(GeyserCustomItemBedrockOptionsBuilder::default()).build(), predicate_strategy: PredicateStrategy::And, old_item: None }
    }
    /// Marks it as an item of the first mappings format
    pub fn old_item(&mut self, old_item: OldCustomItem) -> &mut Self {
        self.old_item = Some(old_item);
        self
    }
    /// Adds a component that is only allowed for items that aren't vanilla on Java.
    ///
    /// Ported from: `GeyserCustomItemDefinition.Builder.geyserComponent`
    pub fn geyser_component<T: std::any::Any + Send + Sync>(&mut self, component: &ItemDataComponent<T>, value: T) -> Result<(), String> {
        self.components.insert(component, value)
    }
    fn build_definition(self) -> Result<GeyserCustomItemDefinition, CustomItemDefinitionError> {
        let icon = self.bedrock_options.icon().map(ToOwned::to_owned).unwrap_or_else(|| self.bedrock_identifier.to_string().replace(':', ".").replace('/', "_"));
        Ok(GeyserCustomItemDefinition { bedrock_identifier: self.bedrock_identifier, display_name: self.display_name, model: self.model, icon, predicates: self.predicates, predicate_strategy: self.predicate_strategy, priority: self.priority, bedrock_options: self.bedrock_options, components: self.components, removed_components: self.removed_components, old_item: self.old_item })
    }
}
impl CustomItemDefinitionBuilder for GeyserCustomItemDefinitionBuilder {
    fn display_name(&mut self, value: String) -> &mut dyn CustomItemDefinitionBuilder { self.display_name = value; self }
    fn priority(&mut self, value: i32) -> &mut dyn CustomItemDefinitionBuilder { self.priority = value; self }
    fn bedrock_options(&mut self, options: Box<dyn CustomItemBedrockOptionsBuilder>) -> &mut dyn CustomItemDefinitionBuilder { self.bedrock_options = options.build(); self }
    fn predicate(&mut self, predicate: ItemPredicateRef) -> &mut dyn CustomItemDefinitionBuilder { self.predicates.push(predicate); self }
    fn predicate_strategy(&mut self, strategy: PredicateStrategy) -> &mut dyn CustomItemDefinitionBuilder { self.predicate_strategy = strategy; self }
    fn component_raw(&mut self, identifier: Identifier, value: ComponentValue, vanilla: bool) -> Result<(), String> {
        if !vanilla { return Err("Geyser-only item components are only valid for non-vanilla custom items".into()); }
        if self.removed_components.contains(&identifier) { return Err(format!("Tried to add earlier removed component {identifier}")); }
        self.components.insert_raw(identifier, value); Ok(())
    }
    fn remove_component(&mut self, identifier: Identifier) -> Result<(), String> {
        if self.components.contains_identifier(&identifier) { return Err(format!("Tried to remove earlier added component {identifier}")); }
        self.removed_components.push(identifier); Ok(())
    }
    fn build(self: Box<Self>) -> Result<Arc<dyn CustomItemDefinition>, CustomItemDefinitionError> { Ok(Arc::new(self.build_definition()?)) }
}

pub struct GeyserNonVanillaCustomItemDefinition { base: GeyserCustomItemDefinition, identifier: Identifier, java_id: i32, translation_string: Option<String> }
/// The methods that panic throw an exception in Java
impl CustomItemDefinition for GeyserNonVanillaCustomItemDefinition {
    fn bedrock_identifier(&self) -> &Identifier { self.base.bedrock_identifier() } fn display_name(&self) -> &str { self.base.display_name() }
    fn model(&self) -> &Identifier { self.base.model() } fn icon(&self) -> String { self.base.icon() }
    /// As in Java
    fn predicates(&self) -> &[ItemPredicateRef] { panic!("predicates are not supported for non-vanilla custom item definitions") }
    /// As in Java
    fn predicate_strategy(&self) -> PredicateStrategy { panic!("predicates are not supported for non-vanilla custom item definitions") }
    /// As in Java
    fn priority(&self) -> i32 { panic!("predicates are not supported for non-vanilla custom item definitions") }
    fn bedrock_options(&self) -> &dyn CustomItemBedrockOptions { self.base.bedrock_options() }
    fn components(&self) -> &ItemDataComponentMap { self.base.components() }
    /// As in Java
    fn removed_components(&self) -> &[Identifier] { panic!("removed components are not supported for non-vanilla custom item definitions") }
}
impl NonVanillaCustomItemDefinition for GeyserNonVanillaCustomItemDefinition { fn identifier(&self) -> &Identifier { &self.identifier } fn java_id(&self) -> i32 { self.java_id } fn translation_string(&self) -> Option<&str> { self.translation_string.as_deref() } }

pub struct GeyserNonVanillaCustomItemDefinitionBuilder { base: GeyserCustomItemDefinitionBuilder, identifier: Identifier, java_id: i32, translation_string: Option<String> }
impl GeyserNonVanillaCustomItemDefinitionBuilder { pub fn new(identifier: Identifier, bedrock_identifier: Identifier, java_id: i32) -> Self { Self { base: GeyserCustomItemDefinitionBuilder::new(bedrock_identifier, identifier.clone()), identifier, java_id, translation_string: None } } }
/// The methods that panic throw an exception in Java
impl CustomItemDefinitionBuilder for GeyserNonVanillaCustomItemDefinitionBuilder {
    fn display_name(&mut self, value: String) -> &mut dyn CustomItemDefinitionBuilder { self.base.display_name(value); self }
    /// As in Java
    fn priority(&mut self, _: i32) -> &mut dyn CustomItemDefinitionBuilder { panic!("predicates are not supported for non-vanilla custom item definitions") }
    fn bedrock_options(&mut self, options: Box<dyn CustomItemBedrockOptionsBuilder>) -> &mut dyn CustomItemDefinitionBuilder { self.base.bedrock_options(options); self }
    /// As in Java
    fn predicate(&mut self, _: ItemPredicateRef) -> &mut dyn CustomItemDefinitionBuilder { panic!("predicates are not supported for non-vanilla custom item definitions") }
    /// As in Java
    fn predicate_strategy(&mut self, _: PredicateStrategy) -> &mut dyn CustomItemDefinitionBuilder { panic!("predicates are not supported for non-vanilla custom item definitions") }
    fn component_raw(&mut self, identifier: Identifier, value: ComponentValue, _: bool) -> Result<(), String> { self.base.components.insert_raw(identifier, value); Ok(()) }
    fn remove_component(&mut self, _: Identifier) -> Result<(), String> { Err("removing default components is not supported for non-vanilla custom items".into()) }
    fn build(self: Box<Self>) -> Result<Arc<dyn CustomItemDefinition>, CustomItemDefinitionError> { Ok(self.build_non_vanilla()?) }
}
impl NonVanillaCustomItemDefinitionBuilder for GeyserNonVanillaCustomItemDefinitionBuilder {
    fn translation_string(&mut self, value: Option<String>) -> &mut dyn NonVanillaCustomItemDefinitionBuilder { self.translation_string = value; self }
    fn build_non_vanilla(self: Box<Self>) -> Result<Arc<dyn NonVanillaCustomItemDefinition>, CustomItemDefinitionError> {
        let Self { base, identifier, java_id, translation_string } = *self;
        let base = base.build_definition()?;
        Ok(Arc::new(GeyserNonVanillaCustomItemDefinition { base, identifier, java_id, translation_string }))
    }
}

#[derive(Default)] pub struct GeyserCustomItemDefinitionProvider;
impl CustomItemDefinitionProvider for GeyserCustomItemDefinitionProvider {
    fn definition_builder(&self, bedrock_identifier: Identifier, model: Identifier) -> Box<dyn CustomItemDefinitionBuilder> { Box::new(GeyserCustomItemDefinitionBuilder::new(bedrock_identifier, model)) }
    fn non_vanilla_definition_builder(&self, java_identifier: Identifier, bedrock_identifier: Identifier, java_id: i32) -> Box<dyn NonVanillaCustomItemDefinitionBuilder> { Box::new(GeyserNonVanillaCustomItemDefinitionBuilder::new(java_identifier, bedrock_identifier, java_id)) }
    fn bedrock_options_builder(&self) -> Box<dyn CustomItemBedrockOptionsBuilder> { Box::new(GeyserCustomItemBedrockOptionsBuilder::default()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use geyserite_api::item::custom::v2::{add_component, component::java, CustomItemDefinitionBuilder};
    #[test]
    fn v2_definition_uses_identifier_icon_and_validates_component_removal() {
        let mut builder = GeyserCustomItemDefinitionBuilder::new(Identifier::parse("example:cool/item").unwrap(), Identifier::parse("example:model").unwrap());
        add_component(&mut builder, &java::max_stack_size(), 16).unwrap();
        assert!(builder.remove_component(Identifier::parse("minecraft:max_stack_size").unwrap()).is_err());
        let definition = builder.build_definition().unwrap();
        assert_eq!(definition.icon(), "example.cool_item");
        assert_eq!(*definition.components().get(&java::max_stack_size()).unwrap(), 16);
    }
}
