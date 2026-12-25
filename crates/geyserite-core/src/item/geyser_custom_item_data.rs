//! Geyser custom item data implementation
//!
//! Ported from: org/geysermc/geyser/item/GeyserCustomItemData.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/GeyserCustomItemData.java

use std::collections::HashSet;
use std::sync::Arc;

use geyserite_api::item::custom::{CustomItemData, CustomItemOptions, CustomRenderOffsets};
use geyserite_api::{
    CreativeCategory, CustomItemBedrockOptionsBuilder, CustomItemDefinitionBuilder, Identifier,
    IdentifierError, ItemConditionPredicate, OldCustomItem, RangeDispatchProperty, TriState,
};

use super::custom_v2::{GeyserCustomItemBedrockOptionsBuilder, GeyserCustomItemDefinitionBuilder};
use super::custom_v2_predicates::GeyserRangeDispatchPredicate;
use crate::constants::GEYSER_CUSTOM_NAMESPACE;

/// Bedrock's own size, which needs no scaling
const DEFAULT_TEXTURE_SIZE: i32 = 16;

/// Geyser implementation of CustomItemData
///
/// Ported from: org/geysermc/geyser/item/GeyserCustomItemData.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/GeyserCustomItemData.java
#[derive(Debug)]
pub struct GeyserCustomItemData {
    name: String,
    custom_item_options: Box<dyn CustomItemOptions>,
    display_name: String,
    icon: String,
    allow_offhand: bool,
    display_handheld: bool,
    creative_category: Option<i32>,
    creative_group: Option<String>,
    texture_size: i32,
    render_offsets: Option<CustomRenderOffsets>,
    tags: HashSet<String>,
}

impl GeyserCustomItemData {
    /// Create new custom item data
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        name: String,
        custom_item_options: Box<dyn CustomItemOptions>,
        display_name: String,
        icon: String,
        allow_offhand: bool,
        display_handheld: bool,
        creative_category: Option<i32>,
        creative_group: Option<String>,
        texture_size: i32,
        render_offsets: Option<CustomRenderOffsets>,
        tags: HashSet<String>,
    ) -> Self {
        Self {
            name,
            custom_item_options,
            display_name,
            icon,
            allow_offhand,
            display_handheld,
            creative_category,
            creative_group,
            texture_size,
            render_offsets,
            tags,
        }
    }

    /// Create a builder for GeyserCustomItemData
    pub fn builder() -> Builder {
        Builder::new()
    }

    /// The part of the current API that is the same for all items
    pub(super) fn bedrock_options(&self) -> Result<GeyserCustomItemBedrockOptionsBuilder, String> {
        let mut options = GeyserCustomItemBedrockOptionsBuilder::default();
        options.icon(Some(self.icon.clone()));
        options.allow_offhand(self.allow_offhand);
        options.display_handheld(self.display_handheld);
        if let Some(id) = self.creative_category {
            let category = usize::try_from(id).ok().and_then(|id| CreativeCategory::VALUES.get(id));
            options.creative_category(*category.ok_or(format!("unknown creative category {id}"))?);
        }
        options.creative_group(self.creative_group.clone());
        let tags = self.tags.iter().map(|tag| Identifier::parse(tag));
        options.tags(Some(tags.collect::<Result<_, _>>().map_err(|error: IdentifierError| error.to_string())?));
        Ok(options)
    }

    /// The same item in the current API
    pub fn to_definition(
        &self,
        java_item: Identifier,
    ) -> Result<GeyserCustomItemDefinitionBuilder, String> {
        let error = |error: IdentifierError| error.to_string();
        let options = Box::new(self.bedrock_options()?);

        let identifier = Identifier::new(GEYSER_CUSTOM_NAMESPACE, self.name.to_lowercase());
        let mut definition =
            GeyserCustomItemDefinitionBuilder::new(identifier.map_err(error)?, java_item);
        definition.display_name(self.display_name.clone());
        definition.bedrock_options(options)?;
        if let Some(data) = self.custom_item_options.custom_model_data() {
            let property = RangeDispatchProperty::CustomModelData;
            definition
                .predicate(Arc::new(GeyserRangeDispatchPredicate::new(property, f64::from(data))));
        }
        if let Some(damage) = self.custom_item_options.damage_predicate() {
            let predicate =
                GeyserRangeDispatchPredicate::new(RangeDispatchProperty::Damage, f64::from(damage));
            definition
                .predicate(Arc::new(GeyserRangeDispatchPredicate { normalized: true, ..predicate }));
        }
        match self.custom_item_options.unbreakable() {
            TriState::True => {
                definition.predicate(Arc::new(ItemConditionPredicate::Unbreakable));
            }
            TriState::False => {
                definition.predicate(ItemConditionPredicate::Unbreakable.negate());
            }
            TriState::NotSet => {}
        }
        definition.old_item(OldCustomItem {
            render_offsets: self.render_offsets.clone(),
            texture_size: self.texture_size,
        });
        Ok(definition)
    }
}

impl CustomItemData for GeyserCustomItemData {
    fn name(&self) -> &str {
        &self.name
    }

    fn custom_item_options(&self) -> &dyn CustomItemOptions {
        &*self.custom_item_options
    }

    fn display_name(&self) -> &str {
        &self.display_name
    }

    fn icon(&self) -> &str {
        &self.icon
    }

    fn allow_offhand(&self) -> bool {
        self.allow_offhand
    }

    fn display_handheld(&self) -> bool {
        self.display_handheld
    }

    fn creative_category(&self) -> Option<i32> {
        self.creative_category
    }

    fn creative_group(&self) -> Option<&str> {
        self.creative_group.as_deref()
    }

    fn texture_size(&self) -> i32 {
        self.texture_size
    }

    fn render_offsets(&self) -> Option<&CustomRenderOffsets> {
        self.render_offsets.as_ref()
    }

    fn tags(&self) -> &HashSet<String> {
        &self.tags
    }
}

/// Builder for GeyserCustomItemData
pub struct Builder {
    pub(crate) name: Option<String>,
    pub(crate) custom_item_options: Option<Box<dyn CustomItemOptions>>,
    pub(crate) display_name: Option<String>,
    pub(crate) icon: Option<String>,
    pub(crate) allow_offhand: bool,
    pub(crate) display_handheld: bool,
    pub(crate) creative_category: Option<i32>,
    pub(crate) creative_group: Option<String>,
    pub(crate) texture_size: i32,
    pub(crate) render_offsets: Option<CustomRenderOffsets>,
    pub(crate) tags: HashSet<String>,
}

impl Builder {
    /// Create a new builder
    pub fn new() -> Self {
        Self {
            name: None,
            custom_item_options: None,
            display_name: None,
            icon: None,
            allow_offhand: true, // Bedrock doesn't give items offhand allowance unless they serve gameplay purpose, but we want to be friendly with Java
            display_handheld: false,
            creative_category: None,
            creative_group: None,
            texture_size: DEFAULT_TEXTURE_SIZE,
            render_offsets: None,
            tags: HashSet::new(),
        }
    }

    /// Set name (will also set display_name and icon if not set)
    pub fn name(&mut self, name: String) -> &mut Self {
        self.name = Some(name);
        self
    }

    /// Set custom item options
    pub fn custom_item_options(&mut self, custom_item_options: Box<dyn CustomItemOptions>) -> &mut Self {
        self.custom_item_options = Some(custom_item_options);
        self
    }

    /// Set display name
    pub fn display_name(&mut self, display_name: String) -> &mut Self {
        self.display_name = Some(display_name);
        self
    }

    /// Set icon
    pub fn icon(&mut self, icon: String) -> &mut Self {
        self.icon = Some(icon);
        self
    }

    /// Set allow offhand
    pub fn allow_offhand(&mut self, allow_offhand: bool) -> &mut Self {
        self.allow_offhand = allow_offhand;
        self
    }

    /// Set display handheld
    pub fn display_handheld(&mut self, display_handheld: bool) -> &mut Self {
        self.display_handheld = display_handheld;
        self
    }

    /// Set creative category
    pub fn creative_category(&mut self, creative_category: i32) -> &mut Self {
        self.creative_category = Some(creative_category);
        self
    }

    /// Set creative group
    pub fn creative_group(&mut self, creative_group: Option<String>) -> &mut Self {
        self.creative_group = creative_group;
        self
    }

    /// Set texture size
    pub fn texture_size(&mut self, texture_size: i32) -> &mut Self {
        self.texture_size = texture_size;
        self
    }

    /// Set render offsets
    pub fn render_offsets(&mut self, render_offsets: Option<CustomRenderOffsets>) -> &mut Self {
        self.render_offsets = render_offsets;
        self
    }

    /// Set tags
    pub fn tags(&mut self, tags: Option<HashSet<String>>) -> &mut Self {
        self.tags = tags.unwrap_or_default();
        self
    }

    /// Build the CustomItemData
    pub fn build(&mut self) -> Result<GeyserCustomItemData, String> {
        let name = self.name.as_ref().ok_or("Name must be set")?.clone();
        let custom_item_options = self
            .custom_item_options
            .take()
            .ok_or("Custom item options must be set")?;

        let display_name = self.display_name.clone().unwrap_or_else(|| name.clone());
        let icon = self.icon.clone().unwrap_or_else(|| name.clone());
        if self.texture_size != DEFAULT_TEXTURE_SIZE {
            tracing::warn!(
                "The custom item {name} is using a non-standard texture size! This feature is \
                 deprecated and will be removed in a future version! Please migrate to attachables \
                 for texture resizing."
            );
        }
        if self.render_offsets.is_some() {
            tracing::warn!(
                "The custom item {name} is using render offsets! These are deprecated and will be \
                 removed in a future version! Please migrate to attachables."
            );
        }

        Ok(GeyserCustomItemData::new(
            name,
            custom_item_options,
            display_name,
            icon,
            self.allow_offhand,
            self.display_handheld,
            self.creative_category,
            self.creative_group.clone(),
            self.texture_size,
            self.render_offsets.clone(),
            self.tags.clone(),
        ))
    }
}

impl Default for Builder {
    fn default() -> Self {
        Self::new()
    }
}
