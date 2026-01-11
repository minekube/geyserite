//! Custom item data trait
//!
//! Ported from: org/geysermc/geyser/api/item/custom/CustomItemData.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/item/custom/CustomItemData.java

use super::{CustomItemOptions, CustomRenderOffsets};
use std::collections::HashSet;

/// This is used to store data for a custom item
///
/// Ported from: org/geysermc/geyser/api/item/custom/CustomItemData.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/item/custom/CustomItemData.java
pub trait CustomItemData: Send + Sync {
    /// Gets the item's name
    fn name(&self) -> &str;

    /// Gets the custom item options of the item
    fn custom_item_options(&self) -> &dyn CustomItemOptions;

    /// Gets the item's display name. By default, this is the item's name.
    fn display_name(&self) -> &str;

    /// Gets the item's icon. By default, this is the item's name.
    fn icon(&self) -> &str;

    /// Gets if the item is allowed to be put into the offhand
    fn allow_offhand(&self) -> bool;

    /// Gets if the item should be displayed as handheld, like a tool
    fn display_handheld(&self) -> bool;

    /// Gets the item's creative category, or tab id
    fn creative_category(&self) -> Option<i32>;

    /// Gets the item's creative group
    fn creative_group(&self) -> Option<&str>;

    /// Gets the item's texture size. This is to resize the item if the texture is not 16x16.
    fn texture_size(&self) -> i32;

    /// Gets the item's render offsets. If it is null, the item will be rendered normally, with no offsets.
    fn render_offsets(&self) -> Option<&CustomRenderOffsets>;

    /// Gets the item's set of tags that can be used in Molang.
    /// Equivalent to "tag:some_tag"
    fn tags(&self) -> &HashSet<String>;
}

/// Builder for CustomItemData
pub trait CustomItemDataBuilder {
    /// Set name (will also set the display name and icon if not set)
    fn name(&mut self, name: String) -> &mut Self;

    /// Set custom item options
    fn custom_item_options(&mut self, custom_item_options: Box<dyn CustomItemOptions>) -> &mut Self;

    /// Set display name
    fn display_name(&mut self, display_name: String) -> &mut Self;

    /// Set icon
    fn icon(&mut self, icon: String) -> &mut Self;

    /// Set allow offhand
    fn allow_offhand(&mut self, allow_offhand: bool) -> &mut Self;

    /// Set display handheld
    fn display_handheld(&mut self, display_handheld: bool) -> &mut Self;

    /// Set creative category
    fn creative_category(&mut self, creative_category: i32) -> &mut Self;

    /// Set creative group
    fn creative_group(&mut self, creative_group: Option<String>) -> &mut Self;

    /// Set texture size
    fn texture_size(&mut self, texture_size: i32) -> &mut Self;

    /// Set render offsets
    fn render_offsets(&mut self, render_offsets: Option<CustomRenderOffsets>) -> &mut Self;

    /// Set tags
    fn tags(&mut self, tags: Option<HashSet<String>>) -> &mut Self;

    /// Build the CustomItemData
    fn build(&self) -> Box<dyn CustomItemData>;
}
