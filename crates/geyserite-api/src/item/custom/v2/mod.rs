//! Custom item API v2 definitions and lifecycle-backed builders.
//!
//! Ported from:
//! - org/geysermc/geyser/api/item/custom/v2/CustomItemDefinition.java
//! - org/geysermc/geyser/api/item/custom/v2/CustomItemBedrockOptions.java
//! - org/geysermc/geyser/api/item/custom/v2/CustomItemIcons.java
//! - org/geysermc/geyser/api/item/custom/v2/NonVanillaCustomItemDefinition.java

pub mod component;

use std::sync::LazyLock;
use std::{collections::HashSet, sync::Arc};

use parking_lot::RwLock;

use crate::{
    item::custom::CustomRenderOffsets,
    predicate::{ItemPredicateRef, PredicateStrategy},
    util::{CreativeCategory, Identifier},
};
use component::{ComponentValue, ItemDataComponent, ItemDataComponentMap};

/// The icons of an item. All of them can be missing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CustomItemIcons {
    /// The Bedrock identifier is used without it
    pub default_icon: Option<String>,
    /// The default icon is used without it
    pub dyed_icon: Option<String>,
}

/// Options which Bedrock item components cannot express.
pub trait CustomItemBedrockOptions: Send + Sync {
    fn icons(&self) -> &CustomItemIcons;
    fn allow_offhand(&self) -> bool;
    fn display_handheld(&self) -> bool;
    fn protection_value(&self) -> i32;
    /// The protection value explicitly set on this definition, or `None` if it was left
    /// unset (in which case a vanilla override should fall back to computing it from the
    /// vanilla item's own armor attribute modifiers instead of using [`Self::protection_value`]'s
    /// clamped-to-zero default).
    ///
    /// Ported from: `GeyserCustomItemBedrockOptions.protectionValue(CustomItemContext)`'s
    /// `protectionValue == -1` sentinel check.
    fn explicit_protection_value(&self) -> Option<i32> {
        Some(self.protection_value())
    }
    fn creative_category(&self) -> CreativeCategory;
    fn creative_group(&self) -> Option<&str>;
    fn tags(&self) -> &HashSet<Identifier>;
    /// The color of an item that can be dyed. The client allows it with any vanilla dye in a
    /// crafting table.
    fn default_dyeable_color(&self) -> Option<i32>;
}

pub trait CustomItemBedrockOptionsBuilder: Send {
    /// Sets the default icon, and removes the dyed one
    fn icon(&mut self, icon: Option<String>) -> &mut dyn CustomItemBedrockOptionsBuilder;
    fn icons(&mut self, icons: CustomItemIcons) -> &mut dyn CustomItemBedrockOptionsBuilder;
    fn allow_offhand(&mut self, allow_offhand: bool) -> &mut dyn CustomItemBedrockOptionsBuilder;
    fn display_handheld(&mut self, display_handheld: bool) -> &mut dyn CustomItemBedrockOptionsBuilder;
    /// Fails if it is negative
    fn protection_value(&mut self, protection_value: i32) -> Result<&mut dyn CustomItemBedrockOptionsBuilder, String>;
    fn creative_category(&mut self, creative_category: CreativeCategory) -> &mut dyn CustomItemBedrockOptionsBuilder;
    fn creative_group(&mut self, creative_group: Option<String>) -> &mut dyn CustomItemBedrockOptionsBuilder;
    fn tag(&mut self, tag: Identifier) -> Result<&mut dyn CustomItemBedrockOptionsBuilder, String>;
    fn tags(&mut self, tags: Option<HashSet<Identifier>>) -> &mut dyn CustomItemBedrockOptionsBuilder;
    /// Makes it possible to dye the item. Fails if the color is not from 0 to 0xFFFFFF.
    fn dyeable(&mut self, default_color: i32) -> Result<&mut dyn CustomItemBedrockOptionsBuilder, String>;
    /// Fails if there is a dyed icon, but the item can't be dyed
    fn build(self: Box<Self>) -> Result<Arc<dyn CustomItemBedrockOptions>, String>;
}

/// The registered Bedrock representation for one Java item model.
pub trait CustomItemDefinition: Send + Sync {
    fn bedrock_identifier(&self) -> &Identifier;
    fn display_name(&self) -> &str;
    fn model(&self) -> &Identifier;
    fn icon(&self) -> String;
    fn predicates(&self) -> &[ItemPredicateRef];
    fn predicate_strategy(&self) -> PredicateStrategy;
    fn priority(&self) -> i32;
    fn bedrock_options(&self) -> &dyn CustomItemBedrockOptions;
    fn components(&self) -> &ItemDataComponentMap;
    fn removed_components(&self) -> &[Identifier];
    /// What only items of the first mappings format have
    ///
    /// Ported from: `GeyserCustomItemDefinition.isOldConvertedItem`
    fn old_item(&self) -> Option<&OldCustomItem> {
        None
    }
}

/// How an item of the first mappings format is held
#[derive(Debug, Clone, PartialEq)]
pub struct OldCustomItem {
    pub render_offsets: Option<CustomRenderOffsets>,
    pub texture_size: i32,
}

pub trait CustomItemDefinitionBuilder: Send {
    fn display_name(&mut self, display_name: String) -> &mut dyn CustomItemDefinitionBuilder;
    fn priority(&mut self, priority: i32) -> &mut dyn CustomItemDefinitionBuilder;
    /// Fails if the options can't be built
    fn bedrock_options(&mut self, options: Box<dyn CustomItemBedrockOptionsBuilder>) -> Result<(), String>;
    fn predicate(&mut self, predicate: ItemPredicateRef) -> &mut dyn CustomItemDefinitionBuilder;
    fn predicate_strategy(&mut self, strategy: PredicateStrategy) -> &mut dyn CustomItemDefinitionBuilder;
    /// Adds a validated typed component through the object-safe builder
    /// boundary. [`add_component`] preserves the generic public operation.
    fn component_raw(&mut self, identifier: Identifier, value: ComponentValue, vanilla: bool) -> Result<(), String>;
    fn remove_component(&mut self, component: Identifier) -> Result<(), String>;
    fn build(self: Box<Self>) -> Result<Arc<dyn CustomItemDefinition>, CustomItemDefinitionError>;
}

/// Adds a typed component to a provider-created definition builder.
pub fn add_component<T: std::any::Any + Send + Sync>(
    builder: &mut dyn CustomItemDefinitionBuilder,
    component: &ItemDataComponent<T>,
    value: T,
) -> Result<(), String> {
    if !component.validates(&value) {
        return Err(format!("invalid value for component {}", component.identifier()));
    }
    builder.component_raw(component.identifier().clone(), Arc::new(value), component.vanilla())
}

/// Definition for a mod item which has no vanilla base item.
pub trait NonVanillaCustomItemDefinition: CustomItemDefinition {
    fn identifier(&self) -> &Identifier;
    fn java_id(&self) -> i32;
    fn translation_string(&self) -> Option<&str>;
}

impl std::fmt::Debug for dyn NonVanillaCustomItemDefinition {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", NonVanillaCustomItemDefinition::identifier(self))
    }
}

pub trait NonVanillaCustomItemDefinitionBuilder: CustomItemDefinitionBuilder {
    fn translation_string(
        &mut self,
        translation_string: Option<String>,
    ) -> &mut dyn NonVanillaCustomItemDefinitionBuilder;
    fn build_non_vanilla(self: Box<Self>)
        -> Result<Arc<dyn NonVanillaCustomItemDefinition>, CustomItemDefinitionError>;
}

/// The standalone core installs this during startup. It keeps API construction
/// canonical instead of allowing extensions to construct disconnected copies.
pub trait CustomItemDefinitionProvider: Send + Sync {
    fn definition_builder(
        &self,
        bedrock_identifier: Identifier,
        model: Identifier,
    ) -> Box<dyn CustomItemDefinitionBuilder>;
    fn non_vanilla_definition_builder(
        &self,
        java_identifier: Identifier,
        bedrock_identifier: Identifier,
        java_id: i32,
    ) -> Box<dyn NonVanillaCustomItemDefinitionBuilder>;
    fn bedrock_options_builder(&self) -> Box<dyn CustomItemBedrockOptionsBuilder>;
}

static CUSTOM_ITEM_DEFINITION_PROVIDER: LazyLock<RwLock<Option<Arc<dyn CustomItemDefinitionProvider>>>> =
    LazyLock::new(|| RwLock::new(None));

pub fn install_custom_item_definition_provider(provider: Arc<dyn CustomItemDefinitionProvider>) {
    *CUSTOM_ITEM_DEFINITION_PROVIDER.write() = Some(provider);
}
pub fn custom_item_definition_builder(
    bedrock_identifier: Identifier,
    model: Identifier,
) -> Result<Box<dyn CustomItemDefinitionBuilder>, CustomItemDefinitionError> {
    CUSTOM_ITEM_DEFINITION_PROVIDER
        .read()
        .as_ref()
        .map(|provider| provider.definition_builder(bedrock_identifier, model))
        .ok_or(CustomItemDefinitionError::ProviderUnavailable)
}
pub fn non_vanilla_custom_item_definition_builder(
    java_identifier: Identifier,
    bedrock_identifier: Identifier,
    java_id: i32,
) -> Result<Box<dyn NonVanillaCustomItemDefinitionBuilder>, CustomItemDefinitionError> {
    if java_id < 0 {
        return Err(CustomItemDefinitionError::NegativeJavaId(java_id));
    }
    CUSTOM_ITEM_DEFINITION_PROVIDER
        .read()
        .as_ref()
        .map(|provider| provider.non_vanilla_definition_builder(java_identifier, bedrock_identifier, java_id))
        .ok_or(CustomItemDefinitionError::ProviderUnavailable)
}
pub fn custom_item_bedrock_options_builder(
) -> Result<Box<dyn CustomItemBedrockOptionsBuilder>, CustomItemDefinitionError> {
    CUSTOM_ITEM_DEFINITION_PROVIDER
        .read()
        .as_ref()
        .map(|provider| provider.bedrock_options_builder())
        .ok_or(CustomItemDefinitionError::ProviderUnavailable)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CustomItemDefinitionError {
    ProviderUnavailable,
    MissingPredicatesForVanillaModel(Identifier),
    ComponentRemoved(Identifier),
    CannotRemoveNonVanillaComponent(Identifier),
    NegativeJavaId(i32),
    Invalid(String),
}

impl std::fmt::Display for CustomItemDefinitionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ProviderUnavailable => write!(f, "custom item definitions are unavailable before Geyser startup"),
            Self::MissingPredicatesForVanillaModel(id) => {
                write!(f, "vanilla model custom item definitions require a predicate: {id}")
            }
            Self::ComponentRemoved(id) => write!(f, "component is already removed: {id}"),
            Self::CannotRemoveNonVanillaComponent(id) => write!(f, "cannot remove non-vanilla component: {id}"),
            Self::NegativeJavaId(id) => write!(f, "Java item network id must be non-negative: {id}"),
            Self::Invalid(message) => f.write_str(message),
        }
    }
}
impl std::error::Error for CustomItemDefinitionError {}
