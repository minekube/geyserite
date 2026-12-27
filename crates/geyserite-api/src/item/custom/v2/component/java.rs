//! Java item-data component value types and canonical component keys.
//!
//! Ported from: org/geysermc/geyser/api/item/custom/v2/component/java/JavaAttackRange.java
//! Ported from: org/geysermc/geyser/api/item/custom/v2/component/java/JavaConsumable.java
//! Ported from: org/geysermc/geyser/api/item/custom/v2/component/java/JavaEquippable.java
//! Ported from: org/geysermc/geyser/api/item/custom/v2/component/java/JavaFoodProperties.java
//! Ported from: org/geysermc/geyser/api/item/custom/v2/component/java/JavaKineticWeapon.java
//! Ported from: org/geysermc/geyser/api/item/custom/v2/component/java/JavaPiercingWeapon.java
//! Ported from: org/geysermc/geyser/api/item/custom/v2/component/java/JavaRepairable.java
//! Ported from: org/geysermc/geyser/api/item/custom/v2/component/java/JavaSwingAnimation.java
//! Ported from: org/geysermc/geyser/api/item/custom/v2/component/java/JavaTool.java
//! Ported from: org/geysermc/geyser/api/item/custom/v2/component/java/JavaUseCooldown.java
//! Ported from: org/geysermc/geyser/api/item/custom/v2/component/java/JavaUseEffects.java
//! Ported from: org/geysermc/geyser/api/item/custom/v2/component/java/JavaItemDataComponents.java
//! Ported from: org/geysermc/geyser/item/custom/impl/JavaAttackRangeImpl.java
//! Ported from: org/geysermc/geyser/item/custom/impl/JavaConsumableImpl.java
//! Ported from: org/geysermc/geyser/item/custom/impl/JavaEquippableImpl.java
//! Ported from: org/geysermc/geyser/item/custom/impl/JavaFoodPropertiesImpl.java
//! Ported from: org/geysermc/geyser/item/custom/impl/JavaKineticWeaponImpl.java
//! Ported from: org/geysermc/geyser/item/custom/impl/JavaPiercingWeaponImpl.java
//! Ported from: org/geysermc/geyser/item/custom/impl/JavaRepairableImpl.java
//! Ported from: org/geysermc/geyser/item/custom/impl/JavaSwingAnimationImpl.java
//! Ported from: org/geysermc/geyser/item/custom/impl/JavaToolImpl.java
//! Ported from: org/geysermc/geyser/item/custom/impl/JavaUseCooldownImpl.java
//! Ported from: org/geysermc/geyser/item/custom/impl/JavaUseEffectsImpl.java

use crate::{
    item::custom::v2::component::{ItemDataComponent, Unit},
    util::Identifier,
};

pub use crate::util::Holders;

#[derive(Debug, Clone, PartialEq)]
pub struct JavaConsumable {
    pub consume_seconds: f32,
    pub animation: ConsumeAnimation,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsumeAnimation {
    None,
    Eat,
    Drink,
    Block,
    Bow,
    Spear,
    Crossbow,
    Spyglass,
    Brush,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JavaEquippable {
    pub slot: EquipmentSlot,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EquipmentSlot {
    Head,
    Chest,
    Legs,
    Feet,
    Body,
    Saddle,
}
#[derive(Debug, Clone, PartialEq)]
pub struct JavaFoodProperties {
    pub nutrition: i32,
    pub saturation: f32,
    pub can_always_eat: bool,
}
#[derive(Debug, Clone, PartialEq)]
pub struct JavaUseCooldown {
    pub seconds: f32,
    pub cooldown_group: Option<Identifier>,
}
#[derive(Debug, Clone, PartialEq)]
pub struct JavaUseEffects {
    pub speed_multiplier: f32,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JavaSwingAnimation {
    pub duration: i32,
}
#[derive(Debug, Clone, PartialEq)]
pub struct JavaAttackRange {
    pub min_reach: f32,
    pub max_reach: f32,
    pub min_creative_reach: f32,
    pub max_creative_reach: f32,
    pub hitbox_margin: f32,
}
#[derive(Debug, Clone, PartialEq)]
pub struct JavaKineticWeapon {
    pub delay_ticks: i32,
    pub dismount_conditions: Option<JavaKineticWeaponCondition>,
}
#[derive(Debug, Clone, PartialEq)]
pub struct JavaKineticWeaponCondition {
    pub max_duration_ticks: i32,
    pub min_speed: f32,
    pub min_relative_speed: f32,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JavaPiercingWeapon;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JavaRepairable {
    pub items: Holders,
}
#[derive(Debug, Clone, PartialEq)]
pub struct JavaTool {
    pub rules: Vec<JavaToolRule>,
    pub default_mining_speed: f32,
    pub can_destroy_blocks_in_creative: bool,
}
#[derive(Debug, Clone, PartialEq)]
pub struct JavaToolRule {
    pub blocks: Holders,
    pub speed: f32,
}

impl JavaConsumable {
    pub fn new(consume_seconds: f32, animation: ConsumeAnimation) -> Result<Self, &'static str> {
        if consume_seconds <= 0.0 {
            Err("consume seconds must be positive")
        } else {
            Ok(Self { consume_seconds, animation })
        }
    }
}
impl JavaFoodProperties {
    pub fn new(nutrition: i32, saturation: f32, can_always_eat: bool) -> Result<Self, &'static str> {
        if nutrition < 0 || saturation < 0.0 {
            Err("food values must be non-negative")
        } else {
            Ok(Self { nutrition, saturation, can_always_eat })
        }
    }
}
impl JavaUseCooldown {
    pub fn new(seconds: f32, cooldown_group: Option<Identifier>) -> Result<Self, &'static str> {
        if seconds <= 0.0 {
            Err("cooldown seconds must be positive")
        } else {
            Ok(Self { seconds, cooldown_group })
        }
    }
}
impl JavaUseEffects {
    pub fn new(speed_multiplier: f32) -> Result<Self, &'static str> {
        if !(0.0..=1.0).contains(&speed_multiplier) {
            Err("speed multiplier must be between zero and one")
        } else {
            Ok(Self { speed_multiplier })
        }
    }
}
impl JavaSwingAnimation {
    pub fn new(duration: i32) -> Result<Self, &'static str> {
        if duration <= 0 {
            Err("swing duration must be positive")
        } else {
            Ok(Self { duration })
        }
    }
}
impl JavaAttackRange {
    pub fn new(
        min_reach: f32,
        max_reach: f32,
        min_creative_reach: f32,
        max_creative_reach: f32,
        hitbox_margin: f32,
    ) -> Result<Self, &'static str> {
        if !(0.0..=64.0).contains(&min_reach)
            || !(0.0..=64.0).contains(&max_reach)
            || !(0.0..=64.0).contains(&min_creative_reach)
            || !(0.0..=64.0).contains(&max_creative_reach)
            || !(0.0..=1.0).contains(&hitbox_margin)
        {
            Err("attack range outside Java API bounds")
        } else {
            Ok(Self { min_reach, max_reach, min_creative_reach, max_creative_reach, hitbox_margin })
        }
    }
}
impl JavaKineticWeaponCondition {
    pub fn new(max_duration_ticks: i32, min_speed: f32, min_relative_speed: f32) -> Result<Self, &'static str> {
        if max_duration_ticks < 0 {
            Err("max duration must be non-negative")
        } else {
            Ok(Self { max_duration_ticks, min_speed, min_relative_speed })
        }
    }
}
impl JavaKineticWeapon {
    pub fn new(
        delay_ticks: i32,
        dismount_conditions: Option<JavaKineticWeaponCondition>,
    ) -> Result<Self, &'static str> {
        if delay_ticks < 0 {
            Err("delay ticks must be non-negative")
        } else {
            Ok(Self { delay_ticks, dismount_conditions })
        }
    }
}
impl JavaToolRule {
    pub fn new(blocks: Holders, speed: f32) -> Result<Self, &'static str> {
        if speed <= 0.0 {
            return Err("speed must be above 0");
        }
        Ok(Self { blocks, speed })
    }
}
impl JavaTool {
    /// Without a default mining speed it is 0, which cannot be set explicitly
    pub fn new(
        rules: Vec<JavaToolRule>,
        default_mining_speed: Option<f32>,
        can_destroy_blocks_in_creative: bool,
    ) -> Result<Self, &'static str> {
        if default_mining_speed.is_some_and(|speed| speed <= 0.0) {
            return Err("default mining speed must be above 0");
        }
        if rules.iter().enumerate().any(|(i, rule)| rules[..i].contains(rule)) {
            return Err("duplicate rule");
        }
        let default_mining_speed = default_mining_speed.unwrap_or(0.0);
        Ok(Self { rules, default_mining_speed, can_destroy_blocks_in_creative })
    }
}

fn id(path: &str) -> Identifier {
    Identifier::new("minecraft", path).expect("valid vanilla component identifier")
}
pub fn consumable() -> ItemDataComponent<JavaConsumable> {
    ItemDataComponent::new(id("consumable"), |_| true, true)
}
pub fn equippable() -> ItemDataComponent<JavaEquippable> {
    ItemDataComponent::new(id("equippable"), |_| true, true)
}
pub fn food() -> ItemDataComponent<JavaFoodProperties> {
    ItemDataComponent::new(id("food"), |_| true, true)
}
pub fn max_damage() -> ItemDataComponent<i32> {
    ItemDataComponent::new(id("max_damage"), |v| *v >= 0, true)
}
pub fn max_stack_size() -> ItemDataComponent<i32> {
    ItemDataComponent::new(id("max_stack_size"), |v| (1..=99).contains(v), true)
}
pub fn use_cooldown() -> ItemDataComponent<JavaUseCooldown> {
    ItemDataComponent::new(id("use_cooldown"), |_| true, true)
}
pub fn enchantable() -> ItemDataComponent<i32> {
    ItemDataComponent::new(id("enchantable"), |v| *v >= 0, true)
}
pub fn tool() -> ItemDataComponent<JavaTool> {
    ItemDataComponent::new(id("tool"), |_| true, true)
}
pub fn repairable() -> ItemDataComponent<JavaRepairable> {
    ItemDataComponent::new(id("repairable"), |_| true, true)
}
pub fn enchantment_glint_override() -> ItemDataComponent<bool> {
    ItemDataComponent::new(id("enchantment_glint_override"), |_| true, true)
}
pub fn attack_range() -> ItemDataComponent<JavaAttackRange> {
    ItemDataComponent::new(id("attack_range"), |_| true, true)
}
pub fn kinetic_weapon() -> ItemDataComponent<JavaKineticWeapon> {
    ItemDataComponent::new(id("kinetic_weapon"), |_| true, true)
}
pub fn piercing_weapon() -> ItemDataComponent<JavaPiercingWeapon> {
    ItemDataComponent::new(id("piercing_weapon"), |_| true, true)
}
/// The old name of [`attack_animation`]
#[deprecated(note = "Use attack_animation() instead")]
pub fn swing_animation() -> ItemDataComponent<JavaSwingAnimation> {
    ItemDataComponent::new(id("swing_animation"), |_| true, true)
}
/// The animation of attacks. Only its duration can be translated for Bedrock.
pub fn attack_animation() -> ItemDataComponent<JavaSwingAnimation> {
    ItemDataComponent::new(id("attack_animation"), |_| true, true)
}
/// Whether players can put it into composters
pub fn compostable() -> ItemDataComponent<Unit> {
    ItemDataComponent::new(id("compostable"), |_| true, true)
}
/// Whether players can put it into the slot for fuel of furnaces
pub fn cooking_fuel() -> ItemDataComponent<Unit> {
    ItemDataComponent::new(id("cooking_fuel"), |_| true, true)
}
pub fn use_effects() -> ItemDataComponent<JavaUseEffects> {
    ItemDataComponent::new(id("use_effects"), |_| true, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tool_needs_positive_speeds_and_different_rules() {
        let blocks = |path| Holders::builder().with(id(path)).build();
        let stone = JavaToolRule::new(blocks("stone"), 2.0).unwrap();
        let dirt = JavaToolRule::new(blocks("dirt"), 2.0).unwrap();
        assert!(JavaToolRule::new(blocks("stone"), 0.0).is_err());

        let tool = JavaTool::new(vec![stone.clone(), dirt], None, true).unwrap();
        assert_eq!(tool.default_mining_speed, 0.0);
        assert!(JavaTool::new(vec![stone.clone(), stone], None, true).is_err());
        assert!(JavaTool::new(Vec::new(), Some(0.0), true).is_err());
        assert_eq!(JavaTool::new(Vec::new(), Some(1.5), true).unwrap().default_mining_speed, 1.5);
    }
}
