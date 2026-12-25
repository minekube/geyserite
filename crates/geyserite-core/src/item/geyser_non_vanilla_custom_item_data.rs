//! Geyser non-vanilla custom item data implementation
//!
//! Ported from: org/geysermc/geyser/item/GeyserNonVanillaCustomItemData.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/GeyserNonVanillaCustomItemData.java

use super::custom_v2::GeyserNonVanillaCustomItemDefinitionBuilder;
use super::geyser_custom_item_data::GeyserCustomItemData;
use geyserite_api::item::custom::v2::add_component;
use geyserite_api::item::custom::v2::component::geyser::{
    self, GeyserBlockPlacer, GeyserChargeable,
};
use geyserite_api::item::custom::v2::component::java::{
    self, ConsumeAnimation, EquipmentSlot, JavaConsumable, JavaEquippable, JavaFoodProperties,
};
use geyserite_api::item::custom::{
    CustomItemData, CustomItemOptions, CustomRenderOffsets, NonVanillaCustomItemData,
};
use geyserite_api::{
    CustomItemBedrockOptionsBuilder, CustomItemDefinitionBuilder, Identifier, IdentifierError,
    NonVanillaCustomItemDefinitionBuilder,
};
use std::collections::HashSet;

/// Geyser implementation of NonVanillaCustomItemData
///
/// Ported from: org/geysermc/geyser/item/GeyserNonVanillaCustomItemData.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/GeyserNonVanillaCustomItemData.java
#[derive(Debug)]
pub struct GeyserNonVanillaCustomItemData {
    base: GeyserCustomItemData,
    identifier: String,
    java_id: i32,
    stack_size: i32,
    max_damage: i32,
    attack_damage: i32,
    tool_type: Option<String>,
    tool_tier: Option<String>,
    armor_type: Option<String>,
    protection_value: i32,
    translation_string: Option<String>,
    repair_materials: Option<HashSet<String>>,
    is_hat: bool,
    is_foil: bool,
    is_tool: bool,
    is_edible: bool,
    can_always_eat: bool,
    is_chargeable: bool,
    block: Option<String>,
}

impl GeyserNonVanillaCustomItemData {
    /// Create a builder for GeyserNonVanillaCustomItemData
    pub fn builder() -> Builder {
        Builder::new()
    }

    /// The same item in the current API
    pub fn to_definition(&self) -> Result<GeyserNonVanillaCustomItemDefinitionBuilder, String> {
        let identifier = |identifier: &str| {
            Identifier::parse(identifier).map_err(|error: IdentifierError| error.to_string())
        };
        let item = identifier(&self.identifier)?;
        let mut options = self.base.bedrock_options()?;
        options.protection_value(self.protection_value);

        let mut definition =
            GeyserNonVanillaCustomItemDefinitionBuilder::new(item.clone(), item, self.java_id);
        definition.display_name(self.base.display_name().to_string());
        definition.bedrock_options(Box::new(options));
        definition.translation_string(self.translation_string.clone());
        add_component(&mut definition, &java::max_stack_size(), self.stack_size)?;
        add_component(&mut definition, &java::max_damage(), self.max_damage)?;
        add_component(&mut definition, &geyser::attack_damage(), self.attack_damage)?;

        let slot = match self.armor_type.as_deref() {
            _ if self.is_hat => Some(EquipmentSlot::Head),
            Some("helmet") => Some(EquipmentSlot::Head),
            Some("chestplate") => Some(EquipmentSlot::Chest),
            Some("leggings") => Some(EquipmentSlot::Legs),
            Some("boots") => Some(EquipmentSlot::Feet),
            _ => None,
        };
        if let Some(slot) = slot {
            add_component(&mut definition, &java::equippable(), JavaEquippable { slot })?;
        }
        if self.is_edible {
            let consumable = JavaConsumable::new(1.6, ConsumeAnimation::Eat)?;
            add_component(&mut definition, &java::consumable(), consumable)?;
            if self.can_always_eat {
                add_component(&mut definition, &java::food(), JavaFoodProperties::new(0, 0.0, true)?)?;
            }
        }
        if let (true, Some(tool)) = (self.is_chargeable, self.tool_type.as_deref()) {
            let is_bow = tool == "bow";
            let max_draw_duration = if is_bow { 1.0 } else { 0.0 };
            let chargeable =
                GeyserChargeable::new(max_draw_duration, is_bow, vec![identifier("arrow")?])?;
            add_component(&mut definition, &geyser::chargeable(), chargeable)?;
        }
        if let Some(block) = &self.block {
            let placer = GeyserBlockPlacer::new(identifier(block)?, false);
            add_component(&mut definition, &geyser::block_placer(), placer)?;
        }
        Ok(definition)
    }
}

impl CustomItemData for GeyserNonVanillaCustomItemData {
    fn name(&self) -> &str {
        self.base.name()
    }

    fn custom_item_options(&self) -> &dyn CustomItemOptions {
        self.base.custom_item_options()
    }

    fn display_name(&self) -> &str {
        self.base.display_name()
    }

    fn icon(&self) -> &str {
        self.base.icon()
    }

    fn allow_offhand(&self) -> bool {
        self.base.allow_offhand()
    }

    fn display_handheld(&self) -> bool {
        self.base.display_handheld()
    }

    fn creative_category(&self) -> Option<i32> {
        self.base.creative_category()
    }

    fn creative_group(&self) -> Option<&str> {
        self.base.creative_group()
    }

    fn texture_size(&self) -> i32 {
        self.base.texture_size()
    }

    fn render_offsets(&self) -> Option<&CustomRenderOffsets> {
        self.base.render_offsets()
    }

    fn tags(&self) -> &HashSet<String> {
        self.base.tags()
    }
}

impl NonVanillaCustomItemData for GeyserNonVanillaCustomItemData {
    fn identifier(&self) -> &str {
        &self.identifier
    }

    fn java_id(&self) -> i32 {
        self.java_id
    }

    fn stack_size(&self) -> i32 {
        self.stack_size
    }

    fn max_damage(&self) -> i32 {
        self.max_damage
    }

    fn attack_damage(&self) -> i32 {
        self.attack_damage
    }

    fn tool_type(&self) -> Option<&str> {
        self.tool_type.as_deref()
    }

    fn tool_tier(&self) -> Option<&str> {
        self.tool_tier.as_deref()
    }

    fn armor_type(&self) -> Option<&str> {
        self.armor_type.as_deref()
    }

    fn protection_value(&self) -> i32 {
        self.protection_value
    }

    fn translation_string(&self) -> Option<&str> {
        self.translation_string.as_deref()
    }

    fn repair_materials(&self) -> Option<&HashSet<String>> {
        self.repair_materials.as_ref()
    }

    fn is_hat(&self) -> bool {
        self.is_hat
    }

    fn is_foil(&self) -> bool {
        self.is_foil
    }

    fn is_tool(&self) -> bool {
        self.is_tool
    }

    fn is_edible(&self) -> bool {
        self.is_edible
    }

    fn can_always_eat(&self) -> bool {
        self.can_always_eat
    }

    fn is_chargeable(&self) -> bool {
        self.is_chargeable
    }

    fn block(&self) -> Option<&str> {
        self.block.as_deref()
    }
}

/// Builder for GeyserNonVanillaCustomItemData
pub struct Builder {
    base_builder: super::geyser_custom_item_data::Builder,
    identifier: Option<String>,
    java_id: i32,
    stack_size: i32,
    max_damage: i32,
    attack_damage: i32,
    tool_type: Option<String>,
    tool_tier: Option<String>,
    armor_type: Option<String>,
    protection_value: i32,
    translation_string: Option<String>,
    repair_materials: Option<HashSet<String>>,
    hat: bool,
    foil: bool,
    tool: bool,
    edible: bool,
    can_always_eat: bool,
    chargeable: bool,
    block: Option<String>,
}

impl Builder {
    /// Create a new builder
    pub fn new() -> Self {
        Self {
            base_builder: super::geyser_custom_item_data::Builder::new(),
            identifier: None,
            java_id: -1,
            stack_size: 64,
            max_damage: 0,
            attack_damage: 0,
            tool_type: None,
            tool_tier: None,
            armor_type: None,
            protection_value: 0,
            translation_string: None,
            repair_materials: None,
            hat: false,
            foil: false,
            tool: false,
            edible: false,
            can_always_eat: false,
            chargeable: false,
            block: None,
        }
    }

    /// Set name
    pub fn name(&mut self, name: String) -> &mut Self {
        self.base_builder.name(name);
        self
    }

    /// Set custom item options (intentionally unused for non-vanilla items)
    ///
    /// For NonVanillaCustomItemData, custom item options are not read because non-vanilla
    /// items do not have Java predicates to match against.
    pub fn custom_item_options(&mut self, _: Box<dyn CustomItemOptions>) -> &mut Self {
        self
    }

    /// Set allow offhand
    pub fn allow_offhand(&mut self, allow_offhand: bool) -> &mut Self {
        self.base_builder.allow_offhand(allow_offhand);
        self
    }

    /// Set display handheld
    pub fn display_handheld(&mut self, display_handheld: bool) -> &mut Self {
        self.base_builder.display_handheld(display_handheld);
        self
    }

    /// Set display name
    pub fn display_name(&mut self, display_name: String) -> &mut Self {
        self.base_builder.display_name(display_name);
        self
    }

    /// Set icon
    pub fn icon(&mut self, icon: String) -> &mut Self {
        self.base_builder.icon(icon);
        self
    }

    /// Set texture size
    pub fn texture_size(&mut self, texture_size: i32) -> &mut Self {
        self.base_builder.texture_size(texture_size);
        self
    }

    /// Set render offsets
    pub fn render_offsets(&mut self, render_offsets: Option<CustomRenderOffsets>) -> &mut Self {
        self.base_builder.render_offsets(render_offsets);
        self
    }

    /// Set tags
    pub fn tags(&mut self, tags: Option<HashSet<String>>) -> &mut Self {
        self.base_builder.tags(tags);
        self
    }

    /// Set identifier
    pub fn identifier(&mut self, identifier: String) -> &mut Self {
        self.identifier = Some(identifier);
        self
    }

    /// Set java id
    pub fn java_id(&mut self, java_id: i32) -> &mut Self {
        self.java_id = java_id;
        self
    }

    /// Set stack size
    pub fn stack_size(&mut self, stack_size: i32) -> &mut Self {
        self.stack_size = stack_size;
        self
    }

    /// Set max damage
    pub fn max_damage(&mut self, max_damage: i32) -> &mut Self {
        self.max_damage = max_damage;
        self
    }

    /// Set attack damage
    pub fn attack_damage(&mut self, attack_damage: i32) -> &mut Self {
        self.attack_damage = attack_damage;
        self
    }

    /// Set tool type
    pub fn tool_type(&mut self, tool_type: Option<String>) -> &mut Self {
        self.tool_type = tool_type;
        self
    }

    /// Set tool tier
    pub fn tool_tier(&mut self, tool_tier: Option<String>) -> &mut Self {
        self.tool_tier = tool_tier;
        self
    }

    /// Set armor type
    pub fn armor_type(&mut self, armor_type: Option<String>) -> &mut Self {
        self.armor_type = armor_type;
        self
    }

    /// Set protection value
    pub fn protection_value(&mut self, protection_value: i32) -> &mut Self {
        self.protection_value = protection_value;
        self
    }

    /// Set translation string
    pub fn translation_string(&mut self, translation_string: Option<String>) -> &mut Self {
        self.translation_string = translation_string;
        self
    }

    /// Set repair materials
    pub fn repair_materials(&mut self, repair_materials: Option<HashSet<String>>) -> &mut Self {
        self.repair_materials = repair_materials;
        self
    }

    /// Set creative category
    pub fn creative_category(&mut self, creative_category: i32) -> &mut Self {
        self.base_builder.creative_category(creative_category);
        self
    }

    /// Set creative group
    pub fn creative_group(&mut self, creative_group: Option<String>) -> &mut Self {
        self.base_builder.creative_group(creative_group);
        self
    }

    /// Set hat
    pub fn hat(&mut self, is_hat: bool) -> &mut Self {
        self.hat = is_hat;
        self
    }

    /// Set foil
    pub fn foil(&mut self, is_foil: bool) -> &mut Self {
        self.foil = is_foil;
        self
    }

    /// Set edible
    pub fn edible(&mut self, is_edible: bool) -> &mut Self {
        self.edible = is_edible;
        self
    }

    /// Set can always eat
    pub fn can_always_eat(&mut self, can_always_eat: bool) -> &mut Self {
        self.can_always_eat = can_always_eat;
        self
    }

    /// Set chargeable
    pub fn chargeable(&mut self, is_chargeable: bool) -> &mut Self {
        self.chargeable = is_chargeable;
        self
    }

    /// Set block
    pub fn block(&mut self, block: Option<String>) -> &mut Self {
        self.block = block;
        self
    }

    /// Build the NonVanillaCustomItemData
    pub fn build(&mut self) -> Result<GeyserNonVanillaCustomItemData, String> {
        let identifier = self.identifier.as_ref().ok_or("Identifier must be set")?.clone();
        if self.java_id == -1 {
            return Err("Java ID must be set".to_string());
        }

        // Create a default CustomItemOptions
        use super::geyser_custom_item_options::GeyserCustomItemOptions;
        self.base_builder.custom_item_options(Box::new(GeyserCustomItemOptions::builder().build()));

        let base = self.base_builder.build()?;

        Ok(GeyserNonVanillaCustomItemData {
            base,
            identifier,
            java_id: self.java_id,
            stack_size: self.stack_size,
            max_damage: self.max_damage,
            attack_damage: self.attack_damage,
            tool_type: self.tool_type.clone(),
            tool_tier: self.tool_tier.clone(),
            armor_type: self.armor_type.clone(),
            protection_value: self.protection_value,
            translation_string: self.translation_string.clone(),
            repair_materials: self.repair_materials.clone(),
            is_hat: self.hat,
            is_foil: self.foil,
            is_tool: self.tool,
            is_edible: self.edible,
            can_always_eat: self.can_always_eat,
            is_chargeable: self.chargeable,
            block: self.block.clone(),
        })
    }
}

impl Default for Builder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::populator::custom_item_context::CustomItemContext;
    use crate::registry::DEFAULT_BEDROCK_PROTOCOL;
    use geyserite_protocol_java::data::DataComponentType;

    /// What the client gets about an item
    fn sent(builder: &mut Builder) -> String {
        builder.name("test".to_string()).identifier("mymod:test".to_string()).java_id(7000);
        let definition = builder.build().unwrap().to_definition().unwrap();
        let definition = Box::new(definition).build_non_vanilla().unwrap();
        assert_eq!((definition.java_id(), definition.identifier().to_string()), (7000, "mymod:test".to_string()));
        let context = CustomItemContext::non_vanilla(definition, 9, DEFAULT_BEDROCK_PROTOCOL).unwrap();
        assert_eq!(context.number(DataComponentType::MaxStackSize), Some(builder.stack_size));
        String::from_utf8_lossy(&context.item_definition().component_data).into_owned()
    }

    #[test]
    fn old_items_become_new_ones() {
        let plain = sent(&mut Builder::new());
        for part in ["minecraft:wearable", "minecraft:food", "minecraft:shooter", "minecraft:block_placer"] {
            assert!(!plain.contains(part), "{part}");
        }
        for (armor, slot) in [
            ("helmet", "slot.armor.head"),
            ("chestplate", "slot.armor.chest"),
            ("leggings", "slot.armor.legs"),
            ("boots", "slot.armor.feet"),
        ] {
            assert!(sent(Builder::new().stack_size(1).armor_type(Some(armor.to_string()))).contains(slot));
        }
        // A hat is always worn on the head
        let hat = sent(Builder::new().hat(true).armor_type(Some("boots".to_string())));
        assert!(hat.contains("slot.armor.head") && !hat.contains("slot.armor.feet"));

        assert!(sent(Builder::new().edible(true).can_always_eat(true)).contains("minecraft:food"));
        let bow = sent(Builder::new().chargeable(true).tool_type(Some("bow".to_string())));
        assert!(bow.contains("minecraft:shooter") && bow.contains("minecraft:arrow"));
        // Without a tool it isn't known how it shoots
        assert!(!sent(Builder::new().chargeable(true)).contains("minecraft:shooter"));
        let block = sent(Builder::new().block(Some("mymod:crate".to_string())));
        assert!(block.contains("minecraft:block_placer") && block.contains("mymod:crate"));
    }

    #[test]
    fn wrong_identifiers_are_an_error() {
        let mut builder = Builder::new();
        builder.name("test".to_string()).identifier("mymod:test".to_string()).java_id(7000);
        let item = builder.block(Some("My Block".to_string())).build().unwrap();
        assert!(item.to_definition().is_err());
    }
}
