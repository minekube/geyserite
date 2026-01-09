//! Non-vanilla custom item data
//!
//! Ported from: org/geysermc/geyser/api/item/custom/NonVanillaCustomItemData.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/item/custom/NonVanillaCustomItemData.java

use std::collections::HashSet;

use super::{CustomItemData, CustomItemOptions, CustomRenderOffsets, HandOffsets};

/// Represents a completely custom item that is not based on an existing vanilla Minecraft item.
///
/// Ported from: org/geysermc/geyser/api/item/custom/NonVanillaCustomItemData.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/item/custom/NonVanillaCustomItemData.java
#[derive(Debug, Clone)]
pub struct NonVanillaCustomItemData {
    // Base CustomItemData fields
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

    // NonVanilla-specific fields
    /// The Java identifier for this item
    pub identifier: String,
    /// The Java item id
    pub java_id: i32,
    /// Stack size
    pub stack_size: i32,
    /// Max damage
    pub max_damage: i32,
    /// Attack damage (visual only, for tools)
    pub attack_damage: i32,
    /// Tool type (e.g., "pickaxe", "axe")
    pub tool_type: Option<String>,
    /// Armor type (e.g., "helmet", "chestplate")
    pub armor_type: Option<String>,
    /// Armor protection value
    pub protection_value: i32,
    /// Translation string for display
    pub translation_string: Option<String>,
    /// Repair materials (item identifiers)
    pub repair_materials: HashSet<String>,
    /// Whether the item is a hat
    pub is_hat: bool,
    /// Whether the item is a foil/enchant glint
    pub is_foil: bool,
    /// Whether the item is edible
    pub is_edible: bool,
    /// Whether the item can always eat (even when full)
    pub can_always_eat: bool,
    /// Whether the item is chargeable (like a bow)
    pub is_chargeable: bool,
    /// The item's block identifier if it places a block
    pub block: Option<String>,
}

impl NonVanillaCustomItemData {
    /// Create a new builder
    pub fn builder() -> NonVanillaCustomItemDataBuilder {
        NonVanillaCustomItemDataBuilder::new()
    }
}

/// Builder for NonVanillaCustomItemData
#[derive(Debug, Clone, Default)]
pub struct NonVanillaCustomItemDataBuilder {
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
    identifier: Option<String>,
    java_id: i32,
    stack_size: i32,
    max_damage: i32,
    attack_damage: i32,
    tool_type: Option<String>,
    armor_type: Option<String>,
    protection_value: i32,
    translation_string: Option<String>,
    repair_materials: HashSet<String>,
    is_hat: bool,
    is_foil: bool,
    is_edible: bool,
    can_always_eat: bool,
    is_chargeable: bool,
    block: Option<String>,
}

impl NonVanillaCustomItemDataBuilder {
    /// Create a new builder
    pub fn new() -> Self {
        Self {
            texture_size: 16,
            stack_size: 64,
            ..Default::default()
        }
    }

    /// Set the name
    pub fn name(mut self, name: impl Into<String>) -> Self {
        let n = name.into();
        if self.display_name.is_none() {
            self.display_name = Some(n.clone());
        }
        if self.icon.is_none() {
            self.icon = Some(n.clone());
        }
        self.name = Some(n);
        self
    }

    /// Set the identifier
    pub fn identifier(mut self, identifier: impl Into<String>) -> Self {
        self.identifier = Some(identifier.into());
        self
    }

    /// Set the Java ID
    pub fn java_id(mut self, java_id: i32) -> Self {
        self.java_id = java_id;
        self
    }

    /// Set stack size
    pub fn stack_size(mut self, size: i32) -> Self {
        self.stack_size = size;
        self
    }

    /// Set max damage
    pub fn max_damage(mut self, damage: i32) -> Self {
        self.max_damage = damage;
        self
    }

    /// Set attack damage
    pub fn attack_damage(mut self, damage: i32) -> Self {
        self.attack_damage = damage;
        self
    }

    /// Set tool type
    pub fn tool_type(mut self, tool_type: impl Into<String>) -> Self {
        self.tool_type = Some(tool_type.into());
        self
    }

    /// Set armor type
    pub fn armor_type(mut self, armor_type: impl Into<String>) -> Self {
        self.armor_type = Some(armor_type.into());
        self
    }

    /// Set protection value
    pub fn protection_value(mut self, value: i32) -> Self {
        self.protection_value = value;
        self
    }

    /// Set as hat
    pub fn hat(mut self, is_hat: bool) -> Self {
        self.is_hat = is_hat;
        self
    }

    /// Set as foil (enchant glint)
    pub fn foil(mut self, is_foil: bool) -> Self {
        self.is_foil = is_foil;
        self
    }

    /// Set as edible
    pub fn edible(mut self, is_edible: bool) -> Self {
        self.is_edible = is_edible;
        self
    }

    /// Set can always eat
    pub fn can_always_eat(mut self, can_always_eat: bool) -> Self {
        self.can_always_eat = can_always_eat;
        self
    }

    /// Set as chargeable
    pub fn chargeable(mut self, is_chargeable: bool) -> Self {
        self.is_chargeable = is_chargeable;
        self
    }

    /// Set block identifier
    pub fn block(mut self, block: impl Into<String>) -> Self {
        self.block = Some(block.into());
        self
    }

    /// Build the NonVanillaCustomItemData
    pub fn build(self) -> Result<NonVanillaCustomItemData, &'static str> {
        let name = self.name.ok_or("name is required")?;
        let identifier = self.identifier.ok_or("identifier is required")?;

        Ok(NonVanillaCustomItemData {
            name: name.clone(),
            custom_item_options: self.custom_item_options,
            display_name: self.display_name.unwrap_or_else(|| name.clone()),
            icon: self.icon.unwrap_or_else(|| name.clone()),
            allow_offhand: self.allow_offhand,
            display_handheld: self.display_handheld,
            creative_category: self.creative_category,
            creative_group: self.creative_group,
            texture_size: self.texture_size,
            render_offsets: self.render_offsets,
            tags: self.tags,
            identifier,
            java_id: self.java_id,
            stack_size: self.stack_size,
            max_damage: self.max_damage,
            attack_damage: self.attack_damage,
            tool_type: self.tool_type,
            armor_type: self.armor_type,
            protection_value: self.protection_value,
            translation_string: self.translation_string,
            repair_materials: self.repair_materials,
            is_hat: self.is_hat,
            is_foil: self.is_foil,
            is_edible: self.is_edible,
            can_always_eat: self.can_always_eat,
            is_chargeable: self.is_chargeable,
            block: self.block,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_non_vanilla_builder() {
        let item = NonVanillaCustomItemData::builder()
            .name("custom_sword")
            .identifier("mymod:custom_sword")
            .java_id(1000)
            .tool_type("sword")
            .attack_damage(7)
            .build()
            .unwrap();

        assert_eq!(item.name, "custom_sword");
        assert_eq!(item.identifier, "mymod:custom_sword");
        assert_eq!(item.java_id, 1000);
        assert_eq!(item.attack_damage, 7);
    }
}
