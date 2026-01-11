//! Non-vanilla custom item data trait
//!
//! Ported from: org/geysermc/geyser/api/item/custom/NonVanillaCustomItemData.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/item/custom/NonVanillaCustomItemData.java

use super::{CustomItemData, CustomItemOptions, CustomRenderOffsets};
use std::collections::HashSet;

/// Represents a completely custom item that is not based on an existing vanilla Minecraft item
///
/// Ported from: org/geysermc/geyser/api/item/custom/NonVanillaCustomItemData.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/item/custom/NonVanillaCustomItemData.java
pub trait NonVanillaCustomItemData: CustomItemData {
    /// Gets the java identifier for this item
    fn identifier(&self) -> &str;

    /// Gets the java item id of the item
    fn java_id(&self) -> i32;

    /// Gets the stack size of the item
    fn stack_size(&self) -> i32;

    /// Gets the max damage of the item
    fn max_damage(&self) -> i32;

    /// Gets the attack damage of the item.
    /// This is purely visual, and only applied to tools
    fn attack_damage(&self) -> i32;

    /// Gets the tool type of the item
    fn tool_type(&self) -> Option<&str>;

    /// Gets the tool tier (deprecated, no longer used)
    #[deprecated]
    fn tool_tier(&self) -> Option<&str>;

    /// Gets the armor type of the item
    fn armor_type(&self) -> Option<&str>;

    /// Gets the armor protection value of the item
    fn protection_value(&self) -> i32;

    /// Gets the item's translation string
    fn translation_string(&self) -> Option<&str>;

    /// Gets repair materials (deprecated, no longer used)
    #[deprecated]
    fn repair_materials(&self) -> Option<&HashSet<String>>;

    /// Gets if the item is a hat. This is used to determine if the item should be rendered on the player's head,
    /// and normally allow the player to equip it. This is not meant for armor.
    fn is_hat(&self) -> bool;

    /// Gets if the item is a foil. This is used to determine if the item should be rendered with an enchantment glint effect.
    fn is_foil(&self) -> bool;

    /// Gets if the item is edible
    fn is_edible(&self) -> bool;

    /// Gets if the food item can always be eaten
    fn can_always_eat(&self) -> bool;

    /// Gets if the item is chargeable, like a bow
    fn is_chargeable(&self) -> bool;

    /// Gets if the item is a tool (deprecated, use display_handheld instead)
    #[deprecated]
    fn is_tool(&self) -> bool {
        self.display_handheld()
    }

    /// Gets the block the item places
    fn block(&self) -> Option<&str>;
}

/// Builder for NonVanillaCustomItemData
pub trait NonVanillaCustomItemDataBuilder {
    /// Set name
    fn name(&mut self, name: String) -> &mut Self;

    /// Set identifier
    fn identifier(&mut self, identifier: String) -> &mut Self;

    /// Set java id
    fn java_id(&mut self, java_id: i32) -> &mut Self;

    /// Set stack size
    fn stack_size(&mut self, stack_size: i32) -> &mut Self;

    /// Set max damage
    fn max_damage(&mut self, max_damage: i32) -> &mut Self;

    /// Set attack damage
    fn attack_damage(&mut self, attack_damage: i32) -> &mut Self;

    /// Set tool type
    fn tool_type(&mut self, tool_type: Option<String>) -> &mut Self;

    /// Set tool tier
    fn tool_tier(&mut self, tool_tier: Option<String>) -> &mut Self;

    /// Set armor type
    fn armor_type(&mut self, armor_type: Option<String>) -> &mut Self;

    /// Set protection value
    fn protection_value(&mut self, protection_value: i32) -> &mut Self;

    /// Set translation string
    fn translation_string(&mut self, translation_string: Option<String>) -> &mut Self;

    /// Set repair materials
    fn repair_materials(&mut self, repair_materials: Option<HashSet<String>>) -> &mut Self;

    /// Set hat
    fn hat(&mut self, is_hat: bool) -> &mut Self;

    /// Set foil
    fn foil(&mut self, is_foil: bool) -> &mut Self;

    /// Set edible
    fn edible(&mut self, is_edible: bool) -> &mut Self;

    /// Set can always eat
    fn can_always_eat(&mut self, can_always_eat: bool) -> &mut Self;

    /// Set chargeable
    fn chargeable(&mut self, is_chargeable: bool) -> &mut Self;

    /// Set block
    fn block(&mut self, block: Option<String>) -> &mut Self;

    /// Set tool (deprecated, use display_handheld instead)
    #[deprecated]
    fn tool(&mut self, is_tool: bool) -> &mut Self {
        self.display_handheld(is_tool)
    }

    /// Set creative category
    fn creative_category(&mut self, creative_category: i32) -> &mut Self;

    /// Set creative group
    fn creative_group(&mut self, creative_group: Option<String>) -> &mut Self;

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

    /// Set texture size
    fn texture_size(&mut self, texture_size: i32) -> &mut Self;

    /// Set render offsets
    fn render_offsets(&mut self, render_offsets: Option<CustomRenderOffsets>) -> &mut Self;

    /// Set tags
    fn tags(&mut self, tags: Option<HashSet<String>>) -> &mut Self;

    /// Build the NonVanillaCustomItemData
    fn build(&self) -> Box<dyn NonVanillaCustomItemData>;
}
