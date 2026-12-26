//! The components of custom items as the ones that Java servers send
//!
//! Ported from: org/geysermc/geyser/item/custom/ComponentConverters.java
//! Ported from: org/geysermc/geyser/item/exception/InvalidItemComponentsException.java

use geyserite_api::item::custom::v2::component::{java, ItemDataComponentMap};
use geyserite_api::Identifier;
use geyserite_protocol_java::data::component::{
    AttackRange, Consumable, CookingFuel, EquipmentSlot, Equippable, FoodProperties, KineticWeapon,
    KineticWeaponCondition, PiercingWeapon, Resolvable, SwingAnimation, SwingAnimationType,
    ToolData, UseCooldown, UseEffects,
};
use geyserite_protocol_java::data::{DataComponentType, DataComponentValue, DataComponents};
use geyserite_protocol_java::data::Sound;

use super::ResolvableComponent;

/// Converts what an item adds and removes. Fails if a component is both.
///
/// For `minecraft:repairable` see [`resolvable_components`], Java ignores it for vanilla items.
pub fn convert_component_patch(
    added: &ItemDataComponentMap,
    removed: &[Identifier],
) -> Result<DataComponents, String> {
    if let Some(component) = added.key_set().find(|component| removed.contains(component)) {
        return Err(format!(
            "Component {component} was present both in the components to add and the components \
             to remove"
        ));
    }

    let mut patch = DataComponents::new();
    if let Some(consumable) = added.get(&java::consumable()) {
        let value = Consumable {
            consume_seconds: consumable.consume_seconds,
            animation: use_animation(consumable.animation),
            sound: sound("minecraft:entity.generic.eat"),
            has_consume_particles: true,
            on_consume_effects: Vec::new(),
        };
        patch.put(DataComponentType::Consumable, DataComponentValue::Consumable(Box::new(value)));
    }
    if let Some(equippable) = added.get(&java::equippable()) {
        patch.set_equippable(Equippable {
            slot: equipment_slot(equippable.slot),
            equip_sound: sound("minecraft:item.armor.equip_generic"),
            model: None,
            camera_overlay: None,
            allowed_entities: None,
            dispensable: false,
            swappable: false,
            damage_on_hurt: false,
            equip_on_interact: false,
            can_be_sheared: false,
            shearing_sound: None,
        });
    }
    if let Some(food) = added.get(&java::food()) {
        let value = FoodProperties {
            nutrition: food.nutrition,
            saturation: food.saturation,
            can_always_eat: food.can_always_eat,
        };
        patch.put(DataComponentType::Food, DataComponentValue::Food(value));
    }
    if let Some(cooldown) = added.get(&java::use_cooldown()) {
        let value = UseCooldown {
            seconds: cooldown.seconds,
            cooldown_group: cooldown.cooldown_group.as_ref().map(Identifier::to_string),
        };
        patch.put(DataComponentType::UseCooldown, DataComponentValue::UseCooldown(Box::new(value)));
    }
    if let Some(tool) = added.get(&java::tool()) {
        let value = ToolData {
            rules: Vec::new(),
            default_mining_speed: 1.0,
            damage_per_block: 1,
            can_destroy_blocks_in_creative: tool.can_destroy_blocks_in_creative,
        };
        patch.put(DataComponentType::Tool, DataComponentValue::Tool(Box::new(value)));
    }
    if let Some(range) = added.get(&java::attack_range()) {
        let value = AttackRange {
            min_reach: range.min_reach,
            max_reach: range.max_reach,
            min_creative_reach: range.min_creative_reach,
            max_creative_reach: range.max_creative_reach,
            hitbox_margin: range.hitbox_margin,
            mob_factor: 1.0,
        };
        patch.put(DataComponentType::AttackRange, DataComponentValue::AttackRange(value));
    }
    if let Some(weapon) = added.get(&java::kinetic_weapon()) {
        let value = KineticWeapon {
            contact_cooldown_ticks: 0,
            delay_ticks: weapon.delay_ticks,
            dismount_conditions: weapon.dismount_conditions.as_ref().map(|condition| {
                KineticWeaponCondition {
                    max_duration_ticks: condition.max_duration_ticks,
                    min_speed: condition.min_speed,
                    min_relative_speed: condition.min_relative_speed,
                }
            }),
            knockback_conditions: None,
            damage_conditions: None,
            forward_movement: 0.0,
            damage_multiplier: 1.0,
            sound: None,
            hit_sound: None,
        };
        patch.put(DataComponentType::KineticWeapon, DataComponentValue::KineticWeapon(Box::new(value)));
    }
    if added.get(&java::piercing_weapon()).is_some() {
        let value =
            PiercingWeapon { deals_knockback: false, dismounts: false, sound: None, hit_sound: None };
        patch.put(DataComponentType::PiercingWeapon, DataComponentValue::PiercingWeapon(Box::new(value)));
    }
    #[expect(deprecated, reason = "it still has to work")]
    let old_name = added.get(&java::swing_animation());
    if let Some(swing) = added.get(&java::attack_animation()).or(old_name) {
        let value =
            SwingAnimation { animation_type: SwingAnimationType::Whack, duration: swing.duration };
        patch.put(DataComponentType::AttackAnimation, DataComponentValue::SwingAnimation(value));
    }
    if let Some(effects) = added.get(&java::use_effects()) {
        let value = UseEffects {
            can_sprint: false,
            interact_vibrations: true,
            speed_multiplier: effects.speed_multiplier,
        };
        patch.put(DataComponentType::UseEffects, DataComponentValue::UseEffects(value));
    }
    // Bedrock doesn't get their values, it only has to know that the item has them
    if added.get(&java::compostable()).is_some() {
        let value = DataComponentValue::Compostable(Resolvable::Constant(0));
        patch.put(DataComponentType::Compostable, value);
    }
    if added.get(&java::cooking_fuel()).is_some() {
        let value = CookingFuel {
            burn_time: Resolvable::Constant(0),
            speed_multiplier: Resolvable::Constant(0.0),
        };
        patch.put(DataComponentType::CookingFuel, DataComponentValue::CookingFuel(Box::new(value)));
    }
    if let Some(glint) = added.get(&java::enchantment_glint_override()) {
        let value = DataComponentValue::Bool(*glint);
        patch.put(DataComponentType::EnchantmentGlintOverride, value);
    }
    let numbers = [
        (java::max_damage(), DataComponentType::MaxDamage),
        (java::max_stack_size(), DataComponentType::MaxStackSize),
        (java::enchantable(), DataComponentType::Enchantable),
    ];
    for (component, converted) in numbers {
        if let Some(value) = added.get(&component) {
            patch.put(converted, DataComponentValue::Int(*value));
        }
    }

    for component in removed {
        if let Some(component) = DataComponentType::from_key(&component.to_string()) {
            patch.mark_removed(component);
        }
    }
    Ok(patch)
}

/// The components of an item that vanilla doesn't have, whose value depends on the server
pub fn resolvable_components(components: &ItemDataComponentMap) -> Vec<ResolvableComponent> {
    let repairable = components.get(&java::repairable());
    let tool = components.get(&java::tool());
    repairable
        .map(|repairable| ResolvableComponent::repairable(repairable.items.clone()))
        .into_iter()
        .chain(tool.map(|tool| ResolvableComponent::tool(tool.clone())))
        .collect()
}

fn sound(name: &str) -> Option<Sound> {
    Some(Sound::Custom { name: name.to_string(), range: None })
}

/// Ordinal of `ItemUseAnimation`
fn use_animation(animation: java::ConsumeAnimation) -> i32 {
    match animation {
        java::ConsumeAnimation::None => 0,
        java::ConsumeAnimation::Eat => 1,
        java::ConsumeAnimation::Drink => 2,
        java::ConsumeAnimation::Block => 3,
        java::ConsumeAnimation::Bow => 4,
        java::ConsumeAnimation::Crossbow => 6,
        java::ConsumeAnimation::Spyglass => 7,
        java::ConsumeAnimation::Brush => 9,
        java::ConsumeAnimation::Spear => 11,
    }
}

fn equipment_slot(slot: java::EquipmentSlot) -> EquipmentSlot {
    match slot {
        java::EquipmentSlot::Head => EquipmentSlot::Helmet,
        java::EquipmentSlot::Chest => EquipmentSlot::Chestplate,
        java::EquipmentSlot::Legs => EquipmentSlot::Leggings,
        java::EquipmentSlot::Feet => EquipmentSlot::Boots,
        java::EquipmentSlot::Body => EquipmentSlot::Body,
        java::EquipmentSlot::Saddle => EquipmentSlot::Saddle,
    }
}
