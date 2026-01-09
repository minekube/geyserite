//! Custom item data types
//!
//! Ported from: org/geysermc/geyser/api/item/custom/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/api/src/main/java/org/geysermc/geyser/api/item/custom

use std::collections::HashSet;
use crate::command::TriState;

/// Custom item options for item registration
///
/// Ported from: org/geysermc/geyser/api/item/custom/CustomItemOptions.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/item/custom/CustomItemOptions.java
#[derive(Debug, Clone, Default)]
pub struct CustomItemOptions {
    /// Whether the item should be unbreakable
    pub unbreakable: TriState,
    /// Custom model data predicate
    pub custom_model_data: Option<i32>,
    /// Damage predicate
    pub damage_predicate: Option<i32>,
    /// Whether this is the default item mapping
    pub default_item: bool,
}

impl CustomItemOptions {
    /// Create a new CustomItemOptions builder
    pub fn builder() -> CustomItemOptionsBuilder {
        CustomItemOptionsBuilder::new()
    }

    /// Check if any options are set
    pub fn has_custom_item_options(&self) -> bool {
        self.unbreakable != TriState::NotSet
            || self.custom_model_data.is_some()
            || self.damage_predicate.is_some()
    }
}

/// Builder for CustomItemOptions
#[derive(Debug, Clone, Default)]
pub struct CustomItemOptionsBuilder {
    unbreakable: TriState,
    custom_model_data: Option<i32>,
    damage_predicate: Option<i32>,
    default_item: bool,
}

impl CustomItemOptionsBuilder {
    /// Create a new builder
    pub fn new() -> Self {
        Self::default()
    }

    /// Set unbreakable
    pub fn unbreakable(mut self, value: bool) -> Self {
        self.unbreakable = TriState::from_bool(value);
        self
    }

    /// Set custom model data
    pub fn custom_model_data(mut self, value: i32) -> Self {
        self.custom_model_data = Some(value);
        self
    }

    /// Set damage predicate
    pub fn damage_predicate(mut self, value: i32) -> Self {
        self.damage_predicate = Some(value);
        self
    }

    /// Set default item
    pub fn default_item(mut self, value: bool) -> Self {
        self.default_item = value;
        self
    }

    /// Build the options
    pub fn build(self) -> CustomItemOptions {
        CustomItemOptions {
            unbreakable: self.unbreakable,
            custom_model_data: self.custom_model_data,
            damage_predicate: self.damage_predicate,
            default_item: self.default_item,
        }
    }
}

/// Custom render offsets
///
/// Ported from: org/geysermc/geyser/api/item/custom/CustomRenderOffsets.java
#[derive(Debug, Clone, Default)]
pub struct CustomRenderOffsets {
    /// Main hand offsets
    pub main_hand: Option<HandOffsets>,
    /// Off hand offsets
    pub off_hand: Option<HandOffsets>,
}

/// Offsets for hand rendering
#[derive(Debug, Clone, Default)]
pub struct HandOffsets {
    /// First person offsets
    pub first_person: Option<RenderOffset>,
    /// Third person offsets
    pub third_person: Option<RenderOffset>,
}

/// Individual render offset
#[derive(Debug, Clone)]
pub struct RenderOffset {
    /// Position offset
    pub position: Option<(f32, f32, f32)>,
    /// Rotation offset
    pub rotation: Option<(f32, f32, f32)>,
    /// Scale
    pub scale: Option<(f32, f32, f32)>,
}

/// Custom item data
///
/// Ported from: org/geysermc/geyser/api/item/custom/CustomItemData.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/item/custom/CustomItemData.java
#[derive(Debug, Clone)]
pub struct CustomItemData {
    /// Item name
    pub name: String,
    /// Custom item options
    pub custom_item_options: CustomItemOptions,
    /// Display name
    pub display_name: String,
    /// Icon texture name
    pub icon: String,
    /// Whether offhand is allowed
    pub allow_offhand: bool,
    /// Whether to display handheld (like tools)
    pub display_handheld: bool,
    /// Creative category
    pub creative_category: Option<i32>,
    /// Creative group
    pub creative_group: Option<String>,
    /// Texture size (for non-16x16 textures)
    pub texture_size: i32,
    /// Render offsets
    pub render_offsets: Option<CustomRenderOffsets>,
    /// Molang tags
    pub tags: HashSet<String>,
}

impl CustomItemData {
    /// Create a new builder
    pub fn builder() -> CustomItemDataBuilder {
        CustomItemDataBuilder::new()
    }
}

/// Builder for CustomItemData
#[derive(Debug, Clone, Default)]
pub struct CustomItemDataBuilder {
    name: Option<String>,
    custom_item_options: CustomItemOptions,
    display_name: Option<String>,
    icon: Option<String>,
    allow_offhand: bool,
    display_handheld: bool,
    creative_category: Option<i32>,
    creative_group: Option<String>,
    texture_size: i32,
    render_offsets: Option<CustomRenderOffsets>,
    tags: HashSet<String>,
}

impl CustomItemDataBuilder {
    /// Create a new builder
    pub fn new() -> Self {
        Self {
            texture_size: 16,
            ..Default::default()
        }
    }

    /// Set name (also sets display_name and icon if not set)
    pub fn name(mut self, name: impl Into<String>) -> Self {
        let name = name.into();
        if self.display_name.is_none() {
            self.display_name = Some(name.clone());
        }
        if self.icon.is_none() {
            self.icon = Some(name.clone());
        }
        self.name = Some(name);
        self
    }

    /// Set custom item options
    pub fn custom_item_options(mut self, options: CustomItemOptions) -> Self {
        self.custom_item_options = options;
        self
    }

    /// Set display name
    pub fn display_name(mut self, name: impl Into<String>) -> Self {
        self.display_name = Some(name.into());
        self
    }

    /// Set icon
    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Set allow offhand
    pub fn allow_offhand(mut self, value: bool) -> Self {
        self.allow_offhand = value;
        self
    }

    /// Set display handheld
    pub fn display_handheld(mut self, value: bool) -> Self {
        self.display_handheld = value;
        self
    }

    /// Set creative category
    pub fn creative_category(mut self, category: i32) -> Self {
        self.creative_category = Some(category);
        self
    }

    /// Set creative group
    pub fn creative_group(mut self, group: impl Into<String>) -> Self {
        self.creative_group = Some(group.into());
        self
    }

    /// Set texture size
    pub fn texture_size(mut self, size: i32) -> Self {
        self.texture_size = size;
        self
    }

    /// Set render offsets
    pub fn render_offsets(mut self, offsets: CustomRenderOffsets) -> Self {
        self.render_offsets = Some(offsets);
        self
    }

    /// Set tags
    pub fn tags(mut self, tags: HashSet<String>) -> Self {
        self.tags = tags;
        self
    }

    /// Build the CustomItemData
    pub fn build(self) -> Result<CustomItemData, &'static str> {
        let name = self.name.ok_or("name is required")?;
        let display_name = self.display_name.unwrap_or_else(|| name.clone());
        let icon = self.icon.unwrap_or_else(|| name.clone());

        Ok(CustomItemData {
            name,
            custom_item_options: self.custom_item_options,
            display_name,
            icon,
            allow_offhand: self.allow_offhand,
            display_handheld: self.display_handheld,
            creative_category: self.creative_category,
            creative_group: self.creative_group,
            texture_size: self.texture_size,
            render_offsets: self.render_offsets,
            tags: self.tags,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_custom_item_options() {
        let options = CustomItemOptions::builder()
            .custom_model_data(123)
            .unbreakable(true)
            .build();

        assert!(options.has_custom_item_options());
        assert_eq!(options.custom_model_data, Some(123));
        assert_eq!(options.unbreakable, TriState::True);
    }

    #[test]
    fn test_custom_item_data() {
        let data = CustomItemData::builder()
            .name("my_sword")
            .display_handheld(true)
            .allow_offhand(false)
            .creative_category(3) // Equipment
            .build()
            .unwrap();

        assert_eq!(data.name, "my_sword");
        assert_eq!(data.display_name, "my_sword");
        assert_eq!(data.icon, "my_sword");
        assert!(data.display_handheld);
        assert!(!data.allow_offhand);
    }

    #[test]
    fn test_custom_item_builder_overrides() {
        let data = CustomItemData::builder()
            .name("item")
            .display_name("Custom Display")
            .icon("custom_icon")
            .build()
            .unwrap();

        assert_eq!(data.name, "item");
        assert_eq!(data.display_name, "Custom Display");
        assert_eq!(data.icon, "custom_icon");
    }
}
