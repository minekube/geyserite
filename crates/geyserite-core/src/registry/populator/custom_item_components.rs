//! What the client has to know about a custom item
//!
//! Ported from: org/geysermc/geyser/registry/populator/CustomItemRegistryPopulator.java

use bedrock_protocol_rs::packet::{ItemDefinition, ItemVersion};
use geyserite_api::item::custom::v2::component::geyser;
use geyserite_api::{
    CreativeCategory, CustomRenderOffsets, Hand, Identifier, ItemConditionPredicate, Offset,
    OffsetXYZ, OldCustomItem,
};
use geyserite_protocol_java::data::component::{
    AttackRange, Consumable, EquipmentSlot, Equippable, KineticWeaponCondition,
};
use geyserite_protocol_java::data::{
    AttributeModifierOperation, AttributeType, DataComponentType, DataComponentValue,
    EquipmentSlotGroup,
};
use valence_nbt::{Compound, List, Value};

use super::custom_item_context::CustomItemContext;
use super::network_nbt::to_network_nbt;
use crate::item::BEDROCK_MAX_STACK_SIZE;
use crate::util::sound::translate_sound_event;

/// Default to high use duration to slow down the player
const DEFAULT_ITEM_USE_DURATION: f32 = 1000.0;
const DEFAULT_ATTACK_RANGE: AttackRange = AttackRange {
    min_reach: 0.0,
    max_reach: 3.0,
    min_creative_reach: 0.0,
    max_creative_reach: 5.0,
    hitbox_margin: 0.3,
    mob_factor: 1.0,
};
const DEFAULT_SPEED_MULTIPLIER: f32 = 0.2;

/// Bedrock's name and id of a use animation, by the ordinal of Java's `ItemUseAnimation`. Those of
/// goat horns and bundles don't exist on Bedrock, and tridents have the one called spear.
const USE_ANIMATIONS: [Option<(&str, i32)>; 12] = [
    Some(("none", 0)),
    Some(("eat", 1)),
    Some(("drink", 2)),
    Some(("block", 3)),
    Some(("bow", 4)),
    Some(("spear", 6)),
    Some(("crossbow", 9)),
    Some(("spyglass", 10)),
    None,
    Some(("brush", 12)),
    None,
    Some(("spear", 6)),
];
/// Ordinal of `ItemUseAnimation.TRIDENT`
const TRIDENT: i32 = 5;

/// The component of this type, as the value it always has
macro_rules! component {
    ($context:expr, $component:ident) => {
        component!($context, $component, $component)
    };
    ($context:expr, $component:ident, $value:ident) => {
        match $context.components.get(DataComponentType::$component) {
            Some(DataComponentValue::$value(value)) => Some(value),
            _ => None,
        }
    };
}

macro_rules! nbt {
    ($($key:literal: $value:expr),* $(,)?) => {
        Compound::from_iter([$(($key.to_string(), Value::from($value))),*])
    };
}

impl CustomItemContext<'_> {
    pub fn item_definition(&self) -> ItemDefinition {
        ItemDefinition {
            identifier: self.definition.bedrock_identifier().to_string(),
            runtime_id: self.runtime_id as i16,
            component_based: true,
            version: ItemVersion::DataDriven,
            component_data: to_network_nbt(&self.component_nbt()),
        }
    }

    /// Ported from: `CustomItemRegistryPopulator.createComponentNbt`
    pub(super) fn component_nbt(&self) -> Compound {
        let mut properties = Compound::new();
        let mut components = Compound::new();
        self.add_basic_info(&mut properties, &mut components);
        add_digger(&mut properties, &mut components);

        let own = self.definition.components();
        if let Some(damage) = own.get(&geyser::attack_damage()) {
            properties.insert("damage", *damage);
            components.insert("minecraft:damage", nbt! { "value": *damage as i8 });
        }

        let can_destroy =
            component!(self, Tool).is_none_or(|tool| tool.can_destroy_blocks_in_creative);
        properties.insert("can_destroy_in_creative", can_destroy);
        components.insert("minecraft:can_destroy_in_creative", nbt! { "value": can_destroy });

        if self.components.contains(DataComponentType::Repairable) {
            // Java wants to limit this to the same item and its repair materials later
            let items = List::Compound(vec![nbt! { "tags": "1" }]);
            let repair_items = List::Compound(vec![nbt! { "items": items, "repair_amount": 1.0f32 }]);
            components.insert("minecraft:repairable", nbt! { "repair_items": repair_items });
        }
        if let Some(equippable) = component!(self, Equippable) {
            self.add_armor(equippable, &mut components);
        }
        if let Some(value) = self.number(DataComponentType::Enchantable).filter(|value| *value > 0) {
            properties.insert("enchantable_slot", "all");
            properties.insert("enchantable_value", value);
            components.insert("minecraft:enchantable", nbt! { "slot": "all", "value": value as i8 });
        }
        if let Some(glint) = component!(self, EnchantmentGlintOverride, Bool) {
            properties.insert("foil", *glint);
            components.insert("minecraft:glint", nbt! { "value": *glint });
        }
        if let Some(color) = self.definition.bedrock_options().default_dyeable_color() {
            // Java has recipes for it, which we don't know yet. So vanilla items that can be dyed,
            // such as leather armor, also need it in their mapping.
            let [_, red, green, blue] = color.to_be_bytes().map(i32::from);
            let color = Value::IntArray(vec![red, green, blue]);
            components.insert("minecraft:dyeable", nbt! { "default_color": color });
        }
        self.add_weapon(&mut components);
        self.add_use(&mut properties, &mut components);
        self.add_placers(&mut components);
        if self.components.contains(DataComponentType::Compostable) {
            components.insert("minecraft:compostable", nbt! { "composting_chance": 1 });
        }
        if self.components.contains(DataComponentType::CookingFuel) {
            // The client only lets an item into the slot for fuel when it has this
            components.insert("minecraft:fuel", nbt! { "duration": 1.0f32 });
        }

        if let Some(old_item) = self.definition.old_item() {
            if let Some(offsets) = old_render_offsets(old_item) {
                components.insert("minecraft:render_offsets", offsets);
            }
        }

        components.insert("item_properties", properties);
        nbt! {
            "name": self.definition.bedrock_identifier().to_string(),
            "id": self.runtime_id,
            "components": components,
        }
    }

    /// Ported from: `CustomItemRegistryPopulator.setupBasicItemInfo`
    fn add_basic_info(&self, properties: &mut Compound, components: &mut Compound) {
        let definition = self.definition.as_ref();
        let options = definition.bedrock_options();

        // Without an icon, Bedrock makes a 3D render of the block that this item places
        let block_placer = definition.components().get(&geyser::block_placer());
        if !block_placer.is_some_and(|placer| placer.use_block_icon) {
            let mut textures = nbt! { "default": definition.icon() };
            if let Some(dyed) = &options.icons().dyed_icon {
                textures.insert("dyed", dyed.clone());
            }
            properties.insert("minecraft:icon", nbt! { "textures": textures });
        }
        if options.creative_category() != CreativeCategory::None {
            properties.insert("creative_category", options.creative_category().id());
            if let Some(group) = options.creative_group() {
                properties.insert("creative_group", group);
            }
        }
        components.insert("minecraft:display_name", nbt! { "value": definition.display_name() });

        // Allows Molang queries
        const CUSTOM_TAG: &str = "geyser:is_custom";
        let tags = options.tags().iter().map(Identifier::to_string);
        let tags = tags.filter(|tag| tag != CUSTOM_TAG);
        let tags = std::iter::once(CUSTOM_TAG.to_string()).chain(tags).collect();
        components.insert("item_tags", List::String(tags));

        properties.insert("allow_off_hand", options.allow_offhand());
        properties.insert("hand_equipped", options.display_handheld());

        let stack_size = self.number(DataComponentType::MaxStackSize).unwrap_or(1);
        let stack_size = stack_size.min(BEDROCK_MAX_STACK_SIZE);
        properties.insert("max_stack_size", stack_size);
        // Without it minecraft:wearable resets the stack size to one, and the client refuses to
        // move any slot holding more than one of the item
        components.insert("minecraft:max_stack_size", nbt! { "value": stack_size as i8 });

        let max_damage = self.number(DataComponentType::MaxDamage).unwrap_or(0);
        let is_unbreakable = definition
            .predicates()
            .iter()
            .any(|predicate| predicate.is_equal(&ItemConditionPredicate::Unbreakable));
        if max_damage > 0 && !is_unbreakable {
            let durability = nbt! {
                "damage_chance": nbt! { "max": 1, "min": 1 },
                "max_durability": max_damage,
            };
            components.insert("minecraft:durability", durability);
        }
    }

    /// Ported from: `CustomItemRegistryPopulator.computeArmorProperties`
    fn add_armor(&self, equippable: &Equippable, components: &mut Compound) {
        let (slot, render_offsets) = match equippable.slot {
            EquipmentSlot::Boots => ("slot.armor.feet", Some("boots")),
            EquipmentSlot::Leggings => ("slot.armor.legs", Some("leggings")),
            EquipmentSlot::Chestplate => ("slot.armor.chest", Some("chestplates")),
            EquipmentSlot::Helmet => ("slot.armor.head", Some("helmets")),
            EquipmentSlot::Body => ("slot.armor", None),
            EquipmentSlot::Saddle => ("slot.saddle", None),
            EquipmentSlot::MainHand | EquipmentSlot::OffHand => return,
        };
        if let (Some(render_offsets), Some(_)) = (render_offsets, self.definition.old_item()) {
            components.insert("render_offsets", render_offsets);
        }
        let options = self.definition.bedrock_options();
        let protection =
            options.explicit_protection_value().unwrap_or_else(|| self.protection(equippable.slot));
        let wearable = nbt! { "slot": slot, "protection": protection };
        components.insert("minecraft:wearable", wearable);
    }

    /// The armor points that the item gives in this slot
    ///
    /// Ported from: `GeyserCustomItemBedrockOptions.protectionValue(CustomItemContext)`
    fn protection(&self, slot: EquipmentSlot) -> i32 {
        let group = match slot {
            EquipmentSlot::MainHand | EquipmentSlot::OffHand => EquipmentSlotGroup::Hand,
            EquipmentSlot::Boots => EquipmentSlotGroup::Feet,
            EquipmentSlot::Leggings => EquipmentSlotGroup::Legs,
            EquipmentSlot::Chestplate => EquipmentSlotGroup::Chest,
            EquipmentSlot::Helmet => EquipmentSlotGroup::Head,
            EquipmentSlot::Body => EquipmentSlotGroup::Body,
            EquipmentSlot::Saddle => EquipmentSlotGroup::Saddle,
        };
        let modifiers = component!(self, AttributeModifiers).map(|it| it.modifiers.as_slice());
        let armor = modifiers.unwrap_or_default().iter().filter(|entry| {
            entry.attribute == AttributeType::Armor as i32
                && (entry.slot == EquipmentSlotGroup::Any || entry.slot == group)
                && entry.operation == AttributeModifierOperation::Add
        });
        armor.map(|entry| entry.amount).sum::<f64>() as i32
    }

    fn add_weapon(&self, components: &mut Compound) {
        let range = component!(self, AttackRange).unwrap_or(&DEFAULT_ATTACK_RANGE);
        let reach = nbt! {
            "reach": nbt! { "min": range.min_reach, "max": range.max_reach },
            "creative_reach": nbt! {
                "min": range.min_creative_reach, "max": range.max_creative_reach
            },
            "hitbox_margin": range.hitbox_margin,
        };
        if let Some(weapon) = component!(self, KineticWeapon) {
            let mut kinetic = reach.clone();
            kinetic.insert("delay", weapon.delay_ticks as i16);
            kinetic.insert("damage_modifier", 0.0f32);
            kinetic.insert("damage_multiplier", weapon.damage_multiplier);
            let conditions = [
                ("damage_conditions", &weapon.damage_conditions),
                ("knockback_conditions", &weapon.knockback_conditions),
                ("dismount_conditions", &weapon.dismount_conditions),
            ];
            for (key, condition) in conditions {
                if let Some(condition) = condition {
                    kinetic.insert(key, kinetic_condition(condition));
                }
            }
            // BDS sends it inside of a second tag, without that the client reads only zeros
            let kinetic = nbt! { "minecraft:kinetic_weapon": kinetic };
            components.insert("minecraft:kinetic_weapon", kinetic);
        }
        if self.components.contains(DataComponentType::PiercingWeapon) {
            components.insert("minecraft:piercing_weapon", reach);
        }
        if let Some(swing) = component!(self, AttackAnimation, SwingAnimation) {
            // Java is in ticks, Bedrock is in seconds
            let duration = swing.duration as f32 / 20.0;
            components.insert("minecraft:swing_duration", nbt! { "value": duration });
        }
    }

    /// What happens while the item is used: eating it, throwing it or drawing it like a bow
    fn add_use(&self, properties: &mut Compound, components: &mut Compound) {
        let own = self.definition.components();
        let vanilla = self.vanilla_mapping.map_or("", |mapping| &mapping.vanilla_bedrock_identifier);

        // Tridents need it for their animation in third person
        let consume = match component!(self, Consumable) {
            Some(Consumable { consume_seconds, animation, .. }) => Some((*consume_seconds, *animation)),
            None if vanilla == "minecraft:trident" => Some((DEFAULT_ITEM_USE_DURATION, TRIDENT)),
            None => None,
        };
        if let Some((_, animation)) = consume {
            let animation = usize::try_from(animation).ok().and_then(|it| USE_ANIMATIONS.get(it));
            if let Some(Some((name, id))) = animation {
                properties.insert("use_animation", *id);
                components.insert("minecraft:use_animation", nbt! { "value": *name });
            }
            let food = component!(self, Food);
            let food = nbt! {
                "can_always_eat": food.is_none_or(|food| food.can_always_eat),
                "nutrition": food.map_or(0, |food| food.nutrition),
                "saturation_modifier": food.map_or(0.0, |food| food.saturation),
                "using_converts_to": Compound::new(),
            };
            components.insert("minecraft:food", food);
        }

        if let Some(cooldown) = component!(self, UseCooldown) {
            let group = cooldown.cooldown_group.as_ref();
            let category = group.unwrap_or(&self.java_identifier).as_str();
            let cooldown = nbt! { "category": category, "duration": cooldown.seconds };
            components.insert("minecraft:cooldown", cooldown);
        }

        // (max draw duration, charge on draw, ammunition)
        let arrow = || vec!["minecraft:arrow".to_string()];
        let chargeable = match vanilla {
            "minecraft:bow" => Some((1.0, false, arrow())),
            "minecraft:crossbow" => Some((0.0, true, arrow())),
            _ => own.get(&geyser::chargeable()).map(|chargeable| {
                let ammunition = chargeable.ammunition.iter().map(Identifier::to_string).collect();
                (chargeable.max_draw_duration, chargeable.charge_on_draw, ammunition)
            }),
        };
        let is_chargeable = chargeable.is_some();
        if let Some((max_draw_duration, charge_on_draw, ammunition)) = chargeable {
            properties.insert("frame_count", if charge_on_draw { 10 } else { 3 });
            let ammunition = ammunition.into_iter().map(|name| {
                nbt! {
                    "item": nbt! { "name": name },
                    "use_offhand": true,
                    "use_in_creative": false,
                    "search_inventory": true,
                }
            });
            let shooter = nbt! {
                "ammunition": List::Compound(ammunition.collect()),
                "charge_on_draw": charge_on_draw,
                "max_draw_duration": max_draw_duration,
                "scale_power_by_draw_duration": true,
            };
            components.insert("minecraft:shooter", shooter);
        }

        let swings_when_thrown = match vanilla {
            "minecraft:experience_bottle"
            | "minecraft:egg"
            | "minecraft:ender_pearl"
            | "minecraft:ender_eye"
            | "minecraft:lingering_potion"
            | "minecraft:snowball"
            | "minecraft:splash_potion" => Some(true),
            _ => own.get(&geyser::throwable()).map(|throwable| throwable.do_swing_animation),
        };
        if let Some(swings) = swings_when_thrown {
            // Allows the item to be thrown while holding down right click
            components.insert("minecraft:throwable", nbt! { "do_swing_animation": swings });
        }
        // The swing animation of throwables also needs it. It's okay that this isn't the actual
        // entity, since we control what really spawns.
        if swings_when_thrown.is_some() || own.get(&geyser::projectile()).is_some() {
            let projectile = nbt! { "projectile_entity": "minecraft:snowball" };
            components.insert("minecraft:projectile", projectile);
        }

        // Bedrock doesn't really use these otherwise
        let kinetic = component!(self, KineticWeapon);
        if swings_when_thrown.is_some() || is_chargeable || consume.is_some() || kinetic.is_some() {
            let duration = consume.map_or(DEFAULT_ITEM_USE_DURATION, |(seconds, _)| seconds);
            // In ticks, unlike the one of the component
            properties.insert("use_duration", (duration * 20.0) as i32);
            let speed = component!(self, UseEffects)
                .map_or(DEFAULT_SPEED_MULTIPLIER, |effects| effects.speed_multiplier);
            let mut modifiers = nbt! { "movement_modifier": speed, "use_duration": duration };
            if let Some(sound) = kinetic.and_then(|weapon| weapon.sound.as_ref()) {
                modifiers.insert("start_sound", translate_sound_event(&sound.name()).sound.clone());
            }
            components.insert("minecraft:use_modifiers", modifiers);
        }
    }

    /// All items that place something need this to prevent double placement
    fn add_placers(&self, components: &mut Compound) {
        let own = self.definition.components();
        let mapping = self.vanilla_mapping;
        let block_placer = match own.get(&geyser::block_placer()) {
            Some(placer) => Some((placer.block.to_string(), placer.use_block_icon)),
            None => match mapping.map_or("", |mapping| &mapping.vanilla_bedrock_identifier) {
                "minecraft:fire_charge" | "minecraft:flint_and_steel" => {
                    Some(("minecraft:fire".to_string(), false))
                }
                block if mapping.is_some_and(|mapping| mapping.default_block_state_id != 0) => {
                    Some((block.to_string(), false))
                }
                _ => None,
            },
        };
        if let Some((block, use_block_icon)) = block_placer {
            let placer = nbt! {
                "block": block,
                "canUseBlockAsIcon": use_block_icon,
                "use_on": List::String(Vec::new()),
            };
            components.insert("minecraft:block_placer", placer);
        }
        if mapping.is_some_and(|mapping| mapping.is_entity_placer) || own.get(&geyser::entity_placer()).is_some() {
            // It's okay that this isn't the actual entity, since we control what really spawns
            let placer = nbt! {
                "dispense_on": List::String(Vec::new()),
                "entity": "minecraft:minecart",
                "use_on": List::String(Vec::new()),
            };
            components.insert("minecraft:entity_placer", placer);
        }
    }
}

fn kinetic_condition(condition: &KineticWeaponCondition) -> Compound {
    nbt! {
        "max_duration": condition.max_duration_ticks as i16,
        "min_speed": condition.min_speed,
        "min_relative_speed": condition.min_relative_speed,
    }
}

/// Ported from: `CustomItemRegistryPopulator.computeToolProperties`
fn add_digger(properties: &mut Compound, components: &mut Compound) {
    let block = nbt! { "name": "", "states": Compound::new(), "tags": "1" };
    let speeds = List::Compound(vec![nbt! { "block": block, "speed": 1 }]);
    let digger = nbt! { "destroy_speeds": speeds, "use_efficiency": false };
    components.insert("minecraft:digger", digger);
    properties.insert("mining_speed", 1.0f32);
}

/// How an item of the first mappings format is held, if it's not like any other item
fn old_render_offsets(item: &OldCustomItem) -> Option<Compound> {
    if let Some(offsets) = &item.render_offsets {
        return Some(render_offsets(offsets));
    }
    if item.texture_size == 16 {
        return None;
    }
    let size = item.texture_size as f32 / 16.0;
    let scale = |x, y, z| nbt! { "scale": List::Float(vec![x, y, z]) };
    let scale1 = (0.075 / f64::from(size)) as f32;
    let scale2 = (0.125 / f64::from(size)) as f32;
    let scale3 = (0.075 / f64::from(size * 2.4)) as f32;
    let third_person = || scale(scale1, scale2, scale1);
    Some(nbt! {
        "main_hand": nbt! {
            "first_person": scale(scale3, scale3, scale3), "third_person": third_person()
        },
        "off_hand": nbt! { "first_person": third_person(), "third_person": third_person() },
    })
}

/// Ported from: `CustomItemRegistryPopulator.toNbtMap`
fn render_offsets(offsets: &CustomRenderOffsets) -> Compound {
    /// Only has the parts that are there, `None` if all are missing
    fn parts(parts: impl IntoIterator<Item = (&'static str, Option<Value>)>) -> Option<Compound> {
        let parts = parts.into_iter().filter_map(|(key, part)| Some((key.to_string(), part?)));
        Some(Compound::from_iter(parts)).filter(|parts| !parts.is_empty())
    }
    let xyz = |xyz: &Option<OffsetXYZ>| {
        xyz.map(|OffsetXYZ { x, y, z }| List::Float(vec![x, y, z]).into())
    };
    let offset = |offset: &Option<Offset>| {
        let Offset { position, rotation, scale } = offset.as_ref()?;
        let values =
            [("position", xyz(position)), ("rotation", xyz(rotation)), ("scale", xyz(scale))];
        parts(values).map(Value::from)
    };
    let hand = |hand: &Option<Hand>| {
        let Hand { first_person, third_person } = hand.as_ref()?;
        parts([("first_person", offset(first_person)), ("third_person", offset(third_person))])
            .map(Value::from)
    };
    parts([("main_hand", hand(&offsets.main_hand)), ("off_hand", hand(&offsets.offhand))])
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use geyserite_api::CustomItemDefinitionBuilder;
    use serde_json::json;

    use super::super::custom_content::mappings_with;
    use super::*;
    use crate::item::custom_v2::GeyserCustomItemDefinitionBuilder;
    use crate::registry::DEFAULT_BEDROCK_PROTOCOL;

    /// The NBT of the only item in a mappings file
    fn nbt_of(java_item: &str, version: i32, item: serde_json::Value, protocol: i32) -> Compound {
        let file = json!({ "format_version": version, "items": { java_item: [item] } });
        let mappings = mappings_with(&[file], protocol);
        let mapping = mappings.get_by_identifier(java_item).unwrap();
        let item = mappings.custom_items(mapping.java_id).unwrap().iter().next().unwrap();
        let definition = item.definition.clone();
        CustomItemContext::new(definition, mapping, item.runtime_id, protocol)
            .unwrap()
            .component_nbt()
    }

    /// The components of an item of the second format, which is only a bit different from Java's
    fn components_of(java_item: &str, components: serde_json::Value) -> Compound {
        let item =
            json!({ "bedrock_identifier": "test", "model": "test", "components": components });
        nbt_of(java_item, 2, item, DEFAULT_BEDROCK_PROTOCOL)
    }

    /// A value of the components, by the names on the way to it
    fn get(nbt: &Compound, path: &[&str]) -> Option<Value> {
        let mut value = nbt.get("components")?;
        for name in path {
            let Value::Compound(compound) = value else { return None };
            value = compound.get(*name)?;
        }
        Some(value.clone())
    }

    #[test]
    fn options_and_components_are_sent() {
        let item = json!({
            "bedrock_identifier": "my_pack:ruby_sword",
            "display_name": "Ruby Sword",
            "model": "my_pack:ruby_sword",
            "bedrock_options": {
                "icon": "ruby",
                "allow_offhand": false,
                "display_handheld": true,
                "protection_value": 3,
                "creative_category": "equipment",
                "creative_group": "itemGroup.name.sword",
                "tags": ["my_pack:sharp", "geyser:is_custom"]
            },
            "components": { "minecraft:enchantable": 10, "attack_range": { "max_reach": 5 } }
        });
        let nbt = nbt_of("minecraft:diamond_sword", 2, item, DEFAULT_BEDROCK_PROTOCOL);
        assert_eq!(nbt.get("name"), Some(&"my_pack:ruby_sword".into()));
        assert_eq!(nbt.get("id"), Some(&20_000.into()));
        assert_eq!(nbt.len(), 3);

        let property = |name| get(&nbt, &["item_properties", name]);
        assert_eq!(get(&nbt, &["minecraft:display_name", "value"]), Some("Ruby Sword".into()));
        let icon = get(&nbt, &["item_properties", "minecraft:icon", "textures", "default"]);
        assert_eq!(icon, Some("ruby".into()));
        assert_eq!(property("creative_category"), Some(3.into()));
        assert_eq!(property("creative_group"), Some("itemGroup.name.sword".into()));
        assert_eq!(property("allow_off_hand"), Some(false.into()));
        assert_eq!(property("hand_equipped"), Some(true.into()));
        assert_eq!(property("enchantable_value"), Some(10.into()));
        let tags = vec!["geyser:is_custom".to_string(), "my_pack:sharp".to_string()];
        assert_eq!(get(&nbt, &["item_tags"]), Some(List::String(tags).into()));
        // The Java item is damageable, needs a repair material, and breaks no block in creative
        let durability = get(&nbt, &["minecraft:durability", "max_durability"]);
        assert_eq!(durability, Some(1561.into()));
        assert!(get(&nbt, &["minecraft:repairable"]).is_some());
        assert_eq!(property("can_destroy_in_creative"), Some(false.into()));
        assert_eq!(property("max_stack_size"), Some(1.into()));
        // It can't be worn
        assert_eq!(get(&nbt, &["minecraft:wearable"]), None);
    }

    #[test]
    fn armor_has_the_points_of_its_attributes() {
        let nbt = components_of("minecraft:diamond_leggings", json!({}));
        let wearable = nbt! { "slot": "slot.armor.legs", "protection": 6 };
        assert_eq!(get(&nbt, &["minecraft:wearable"]), Some(wearable.into()));
        assert_eq!(get(&nbt, &["render_offsets"]), None);

        let item = json!({ "name": "leggings" });
        let nbt = nbt_of("minecraft:diamond_leggings", 1, item, DEFAULT_BEDROCK_PROTOCOL);
        assert_eq!(get(&nbt, &["minecraft:wearable", "protection"]), Some(6.into()));
        assert_eq!(get(&nbt, &["render_offsets"]), Some("leggings".into()));
    }

    #[test]
    fn unbreakable_items_have_no_durability() {
        let item = |unbreakable| json!({ "name": "pickaxe", "unbreakable": unbreakable });
        let durability = |unbreakable| {
            let item = item(unbreakable);
            let nbt = nbt_of("minecraft:iron_pickaxe", 1, item, DEFAULT_BEDROCK_PROTOCOL);
            get(&nbt, &["minecraft:durability", "max_durability"])
        };
        assert_eq!(durability(true), None);
        assert_eq!(durability(false), Some(250.into()));
    }

    #[test]
    fn stack_sizes_are_sent_twice() {
        let stack_size = |nbt: &Compound| {
            let component = get(nbt, &["minecraft:max_stack_size", "value"]).unwrap();
            (get(nbt, &["item_properties", "max_stack_size"]).unwrap(), component)
        };
        // Also if they can be worn
        let hat = json!({ "name": "hat" });
        let hat = nbt_of("minecraft:carved_pumpkin", 1, hat, DEFAULT_BEDROCK_PROTOCOL);
        assert_eq!(stack_size(&hat), (64.into(), 64i8.into()));
        // More than what Bedrock can have
        let stick = components_of("minecraft:stick", json!({ "max_stack_size": 99 }));
        assert_eq!(stack_size(&stick), (64.into(), 64i8.into()));
    }

    #[test]
    fn dyeable_items_have_their_color_and_icon() {
        let item = json!({
            "bedrock_identifier": "hat", "model": "hat", "bedrock_options": {
                "icons": { "default": "hat", "dyed": "hat_dyed" },
                "dyeable": { "default_color": "A06540" }
            }
        });
        let nbt = nbt_of("minecraft:leather_helmet", 2, item, DEFAULT_BEDROCK_PROTOCOL);
        let icon = |name| get(&nbt, &["item_properties", "minecraft:icon", "textures", name]);
        assert_eq!((icon("default"), icon("dyed")), (Some("hat".into()), Some("hat_dyed".into())));
        let color = get(&nbt, &["minecraft:dyeable", "default_color"]);
        assert_eq!(color, Some(Value::IntArray(vec![0xA0, 0x65, 0x40])));
        // Vanilla items that can be dyed need it in their mapping too
        let nbt = components_of("minecraft:leather_helmet", json!({}));
        assert_eq!(get(&nbt, &["minecraft:dyeable"]), None);
    }

    #[test]
    fn spears_are_used_as_in_java() {
        let nbt = components_of("minecraft:iron_spear", json!({}));
        let kinetic =
            |name| get(&nbt, &["minecraft:kinetic_weapon", "minecraft:kinetic_weapon", name]);
        assert_eq!(kinetic("damage_multiplier"), Some(0.95f32.into()));
        for condition in ["damage_conditions", "knockback_conditions", "dismount_conditions"] {
            assert!(kinetic(condition).is_some(), "{condition}");
        }
        let modifier = |name| get(&nbt, &["minecraft:use_modifiers", name]);
        assert_eq!(modifier("use_duration"), Some(1000.0f32.into()));
        assert_eq!(modifier("start_sound"), Some("item.spear.use".into()));

        // The weapon of a mapping has no sound
        let nbt = components_of("minecraft:stick", json!({ "kinetic_weapon": { "delay_ticks": 5 } }));
        assert!(get(&nbt, &["minecraft:use_modifiers"]).is_some());
        assert_eq!(get(&nbt, &["minecraft:use_modifiers", "start_sound"]), None);
    }

    #[test]
    fn items_can_be_fuel_and_go_into_composters() {
        let nbt = components_of(
            "minecraft:diamond",
            json!({ "cooking_fuel": {}, "compostable": {}, "attack_animation": { "duration": 10 } }),
        );
        assert_eq!(get(&nbt, &["minecraft:fuel"]), Some(nbt! { "duration": 1.0f32 }.into()));
        let compostable = nbt! { "composting_chance": 1 };
        assert_eq!(get(&nbt, &["minecraft:compostable"]), Some(compostable.into()));
        let swing = |nbt: &Compound| get(nbt, &["minecraft:swing_duration", "value"]);
        assert_eq!(swing(&nbt), Some(0.5f32.into()));
        // The old name still works
        let nbt = components_of("minecraft:diamond", json!({ "swing_animation": { "duration": 4 } }));
        assert_eq!(swing(&nbt), Some(0.2f32.into()));
        assert_eq!(get(&nbt, &["minecraft:fuel"]), None);
    }

    #[test]
    fn old_items_can_be_held_in_another_way() {
        let render_offsets = |item| {
            let nbt = nbt_of("minecraft:stick", 1, item, DEFAULT_BEDROCK_PROTOCOL);
            get(&nbt, &["minecraft:render_offsets"])
        };
        let floats = |x: f32, y: f32, z: f32| List::Float(vec![x, y, z]);
        assert_eq!(render_offsets(json!({ "name": "wand" })), None);

        let position = json!({ "x": 1, "y": 2.5, "z": -3 });
        let hand = json!({ "first_person": { "position": position }, "third_person": {} });
        let item = json!({
            "name": "wand", "texture_size": 32, "render_offsets": { "main_hand": hand }
        });
        let position = nbt! { "position": floats(1.0, 2.5, -3.0) };
        let expected = nbt! { "main_hand": nbt! { "first_person": position } };
        assert_eq!(render_offsets(item), Some(expected.into()));

        let hand = |first, third| {
            nbt! { "first_person": nbt! { "scale": first }, "third_person": nbt! { "scale": third } }
        };
        let third = || floats(0.0375, 0.0625, 0.0375);
        let first = (0.075 / f64::from(2.0 * 2.4f32)) as f32;
        let expected = nbt! {
            "main_hand": hand(floats(first, first, first), third()),
            "off_hand": hand(third(), third()),
        };
        let item = json!({ "name": "wand", "texture_size": 32 });
        assert_eq!(render_offsets(item), Some(expected.into()));
    }

    #[test]
    fn food_can_be_eaten() {
        let nbt = components_of(
            "minecraft:stick",
            json!({
                "consumable": { "animation": "drink", "consume_seconds": 2 },
                "food": { "nutrition": 4, "saturation": 2.5 },
                "use_cooldown": { "seconds": 3 }
            }),
        );
        let food = nbt! {
            "can_always_eat": false,
            "nutrition": 4,
            "saturation_modifier": 2.5f32,
            "using_converts_to": Compound::new(),
        };
        assert_eq!(get(&nbt, &["minecraft:food"]), Some(food.into()));
        assert_eq!(get(&nbt, &["minecraft:use_animation", "value"]), Some("drink".into()));
        assert_eq!(get(&nbt, &["item_properties", "use_animation"]), Some(2.into()));
        assert_eq!(get(&nbt, &["item_properties", "use_duration"]), Some(40.into()));
        let cooldown = nbt! { "category": "minecraft:stick", "duration": 3.0f32 };
        assert_eq!(get(&nbt, &["minecraft:cooldown"]), Some(cooldown.into()));
        let modifiers = nbt! { "movement_modifier": 0.2f32, "use_duration": 2.0f32 };
        assert_eq!(get(&nbt, &["minecraft:use_modifiers"]), Some(modifiers.into()));
    }

    #[test]
    fn some_vanilla_items_are_used_in_their_own_way() {
        let trident = components_of("minecraft:trident", json!({}));
        let animation = get(&trident, &["minecraft:use_animation", "value"]);
        assert_eq!(animation, Some("spear".into()));
        let use_duration = get(&trident, &["item_properties", "use_duration"]);
        assert_eq!(use_duration, Some(20_000.into()));
        let always = get(&trident, &["minecraft:food", "can_always_eat"]);
        assert_eq!(always, Some(true.into()));

        let bow = components_of("minecraft:bow", json!({}));
        let draw = |name| get(&bow, &["minecraft:shooter", name]);
        assert_eq!(draw("max_draw_duration"), Some(1.0f32.into()));
        assert_eq!(draw("charge_on_draw"), Some(false.into()));
        assert_eq!(get(&bow, &["item_properties", "frame_count"]), Some(3.into()));

        let snowball = components_of("minecraft:snowball", json!({}));
        let throwable = nbt! { "do_swing_animation": true };
        assert_eq!(get(&snowball, &["minecraft:throwable"]), Some(throwable.into()));
        assert!(get(&snowball, &["minecraft:projectile"]).is_some());

        // Java's oak door places a block, fire charges place fire
        let block = |item| {
            get(&components_of(item, json!({})), &["minecraft:block_placer", "block"])
        };
        assert_eq!(block("minecraft:oak_door"), Some("minecraft:wooden_door".into()));
        assert_eq!(block("minecraft:fire_charge"), Some("minecraft:fire".into()));
        assert_eq!(block("minecraft:stick"), None);
        let minecart = components_of("minecraft:minecart", json!({}));
        assert!(get(&minecart, &["minecraft:entity_placer"]).is_some());
    }

    #[test]
    fn the_block_of_the_definition_wins() {
        let door = Identifier::parse("my_pack:door").unwrap();
        let mut builder = GeyserCustomItemDefinitionBuilder::new(door.clone(), door.clone());
        // Only Geyser itself can give this component to a vanilla item
        let placer = geyser::GeyserBlockPlacer { block: door, use_block_icon: true };
        builder.geyser_component(&geyser::block_placer(), placer).unwrap();
        let definition = Box::new(builder).build().unwrap();
        let mappings = mappings_with(&[], DEFAULT_BEDROCK_PROTOCOL);
        let mapping = mappings.get_by_identifier("minecraft:oak_door").unwrap();
        let nbt = CustomItemContext::new(definition, mapping, 1, DEFAULT_BEDROCK_PROTOCOL)
            .unwrap()
            .component_nbt();
        let placer = |name| get(&nbt, &["minecraft:block_placer", name]);
        assert_eq!(placer("block"), Some("my_pack:door".into()));
        assert_eq!(placer("canUseBlockAsIcon"), Some(true.into()));
        assert_eq!(get(&nbt, &["item_properties", "minecraft:icon"]), None);
    }
}
