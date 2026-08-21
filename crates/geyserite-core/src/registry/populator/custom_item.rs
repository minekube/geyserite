//! Registration and selection storage for custom item v2 definitions.
//!
//! Ported from: org/geysermc/geyser/registry/populator/CustomItemRegistryPopulator.java

use std::{collections::{HashMap, HashSet}, path::Path, sync::Arc};

use geyserite_api::{
    event::lifecycle::CustomItemDefinitionRegistrar, CustomItemDefinition,
    GeyserDefineCustomItemsEvent, Identifier, ItemPredicateContext, NonVanillaCustomItemDefinition,
    PredicateStrategy,
};
use geyserite_api::item::custom::v2::component::{geyser, java};
use parking_lot::RwLock;

use crate::{
    event::GeyserEventBus,
    registry::{mappings::{mappings_config_reader::MappingsConfigReader, MappingsType}, DEFAULT_BEDROCK_PROTOCOL},
};

/// A Bedrock runtime definition registered by the v2 custom-item pipeline.
#[derive(Clone)]
pub struct RegisteredCustomItem {
    pub java_identifier: Identifier,
    pub bedrock_identifier: Identifier,
    pub runtime_id: i32,
    pub definition: Arc<dyn CustomItemDefinition>,
}

/// Standalone registry populated from `custom_mappings` and lifecycle listeners.
#[derive(Default)]
pub struct CustomItemRegistry {
    definitions: RwLock<HashMap<Identifier, Vec<Arc<dyn CustomItemDefinition>>>>,
    non_vanilla: RwLock<HashMap<Identifier, Vec<Arc<dyn NonVanillaCustomItemDefinition>>>>,
    registered: RwLock<HashMap<i32, Vec<RegisteredCustomItem>>>,
}

impl CustomItemRegistry {
    pub fn load_from_directory(self: &Arc<Self>, directory: &Path, event_bus: &GeyserEventBus, first_runtime_id: i32) {
        MappingsConfigReader::load_custom_mappings_from_directory(&MappingsType::items(), directory, &mut |identifier, definition| {
            let _ = self.register(identifier, definition);
        });
        let mut event = GeyserDefineCustomItemsEvent::new(self.clone());
        geyserite_api::EventBus::fire(event_bus, &mut event);
        self.freeze_for_protocol(DEFAULT_BEDROCK_PROTOCOL, first_runtime_id);
    }

    /// Loads standalone mappings and fires the lifecycle event. Runtime IDs are deliberately
    /// assigned later, once every Bedrock item palette has determined its own next free ID.
    pub fn load(self: &Arc<Self>, event_bus: &GeyserEventBus) {
        MappingsConfigReader::load_custom_mappings_from_json(&MappingsType::items(), &mut |identifier, definition| {
            let _ = self.register(identifier, definition);
        });
        let mut event = GeyserDefineCustomItemsEvent::new(self.clone());
        geyserite_api::EventBus::fire(event_bus, &mut event);
    }

    pub fn registered(&self) -> Vec<RegisteredCustomItem> { self.registered_for_protocol(DEFAULT_BEDROCK_PROTOCOL) }
    pub fn registered_for_protocol(&self, protocol_version: i32) -> Vec<RegisteredCustomItem> { self.registered.read().get(&protocol_version).cloned().unwrap_or_default() }
    pub fn definitions_for(&self, identifier: &Identifier) -> Vec<Arc<dyn CustomItemDefinition>> { self.definitions.read().get(identifier).cloned().unwrap_or_default() }

    /// Selects the first matching v2 definition in Java's priority/predicate
    /// order. Runtime IDs are assigned only after this definition set freezes.
    pub fn select_definition(&self, identifier: &Identifier, context: &dyn ItemPredicateContext) -> Option<Arc<dyn CustomItemDefinition>> {
        self.select_definition_for_model(identifier, None, context)
    }

    /// Mirrors Java's `allCustomItems.get(itemModel)` lookup before predicate evaluation.
    pub fn select_definition_for_model(&self, identifier: &Identifier, model: Option<&Identifier>, context: &dyn ItemPredicateContext) -> Option<Arc<dyn CustomItemDefinition>> {
        let mut definitions = self.definitions_for(identifier);
        if let Some(model) = model {
            definitions.retain(|definition| definition.model() == model);
        }
        definitions.sort_by(|left, right| right.priority().cmp(&left.priority()).then_with(|| right.predicates().len().cmp(&left.predicates().len())));
        definitions.into_iter().find(|definition| match definition.predicate_strategy() {
            PredicateStrategy::And => definition.predicates().iter().all(|predicate| predicate.test(context)),
            PredicateStrategy::Or => definition.predicates().iter().any(|predicate| predicate.test(context)),
        })
    }

    /// Assigns protocol-local runtime IDs after a palette has loaded its vanilla definitions.
    pub fn freeze_for_protocol(&self, protocol_version: i32, first_runtime_id: i32) {
        let mut seen_bedrock = HashSet::new();
        let mut entries = Vec::new();
        let mut next = first_runtime_id;
        for (java_identifier, definitions) in self.definitions.read().iter() {
            for definition in definitions {
                if seen_bedrock.insert(definition.bedrock_identifier().clone()) {
                    entries.push(RegisteredCustomItem { java_identifier: java_identifier.clone(), bedrock_identifier: definition.bedrock_identifier().clone(), runtime_id: next, definition: definition.clone() });
                    next += 1;
                }
            }
        }
        self.registered.write().insert(protocol_version, entries);
    }

    pub fn runtime_id_for(&self, protocol_version: i32, definition: &Arc<dyn CustomItemDefinition>) -> Option<i32> {
        self.registered_for_protocol(protocol_version).into_iter().find_map(|registered| Arc::ptr_eq(&registered.definition, definition).then_some(registered.runtime_id))
    }

    /// Creates the mandatory data-driven definition root. Java's component converter appends
    /// `item_properties` and `components` beneath this same root for each API component.
    pub fn bedrock_component_data(registered: &RegisteredCustomItem) -> Vec<u8> {
        let mut root = valence_nbt::Compound::new();
        root.insert("name", registered.bedrock_identifier.to_string());
        root.insert("id", registered.runtime_id);
        let definition = &registered.definition;
        let components = definition.components();
        let mut properties = valence_nbt::Compound::new();
        let mut bedrock_components = valence_nbt::Compound::new();

        properties.insert("allow_off_hand", definition.bedrock_options().allow_offhand() as i8);
        properties.insert("hand_equipped", definition.bedrock_options().display_handheld() as i8);
        properties.insert("max_stack_size", components.get(&java::max_stack_size()).copied().unwrap_or(1));
        let block_placer = components.get(&geyser::block_placer());
        if !block_placer.is_some_and(|placer| placer.use_block_icon) {
            let mut icon = valence_nbt::Compound::new();
            let mut textures = valence_nbt::Compound::new();
            textures.insert("default", definition.icon());
            icon.insert("textures", valence_nbt::Value::Compound(textures));
            properties.insert("minecraft:icon", valence_nbt::Value::Compound(icon));
        }
        let options = definition.bedrock_options();
        if options.creative_category() != geyserite_api::CreativeCategory::None {
            properties.insert("creative_category", options.creative_category().id());
            if let Some(group) = options.creative_group() {
                properties.insert("creative_group", group);
            }
        }

        let mut display_name = valence_nbt::Compound::new();
        display_name.insert("value", definition.display_name());
        bedrock_components.insert("minecraft:display_name", valence_nbt::Value::Compound(display_name));
        bedrock_components.insert("tag:geyser:is_custom", valence_nbt::Value::Compound(valence_nbt::Compound::new()));
        let tags = definition.bedrock_options().tags().iter().map(ToString::to_string).collect::<Vec<_>>();
        bedrock_components.insert("item_tags", valence_nbt::Value::List(valence_nbt::List::String(
            std::iter::once("geyser:is_custom".to_string()).chain(tags).collect(),
        )));
        if let Some(max_damage) = components.get(&java::max_damage()).filter(|value| **value > 0) {
            let mut chance = valence_nbt::Compound::new();
            chance.insert("max", 1i32);
            chance.insert("min", 1i32);
            let mut durability = valence_nbt::Compound::new();
            durability.insert("damage_chance", valence_nbt::Value::Compound(chance));
            durability.insert("max_durability", *max_damage);
            bedrock_components.insert("minecraft:durability", valence_nbt::Value::Compound(durability));
        }
        add_digger(&mut properties, &mut bedrock_components);
        if let Some(value) = components.get(&geyser::attack_damage()) {
            properties.insert("damage", *value);
            bedrock_components.insert("minecraft:damage", valence_nbt::Value::Compound(valence_nbt::Compound::from_iter([("value".to_string(), valence_nbt::Value::Byte(*value as i8))])));
        }
        if let Some(value) = components.get(&java::enchantable()).filter(|value| **value > 0) {
            properties.insert("enchantable_slot", "all");
            properties.insert("enchantable_value", *value);
            bedrock_components.insert("minecraft:enchantable", valence_nbt::Value::Compound(valence_nbt::Compound::from_iter([("slot".to_string(), valence_nbt::Value::String("all".to_string())), ("value".to_string(), valence_nbt::Value::Byte(*value as i8))])));
        }
        if let Some(value) = components.get(&java::enchantment_glint_override()) {
            properties.insert("foil", *value as i8);
            bedrock_components.insert("minecraft:glint", valence_nbt::Value::Compound(valence_nbt::Compound::from_iter([("value".to_string(), valence_nbt::Value::Byte(*value as i8))])));
        }
        if let Some(tool) = components.get(&java::tool()) {
            properties.insert("can_destroy_in_creative", tool.can_destroy_blocks_in_creative as i8);
            bedrock_components.insert("minecraft:can_destroy_in_creative", bool_component(tool.can_destroy_blocks_in_creative));
        } else {
            properties.insert("can_destroy_in_creative", 1i8);
            bedrock_components.insert("minecraft:can_destroy_in_creative", bool_component(true));
        }
        if let Some(repairable) = components.get(&java::repairable()) {
            if let java::Holders::Entries(identifiers) = &repairable.items {
                let repair_items = identifiers.iter().map(|identifier| compound([("name", valence_nbt::Value::String(identifier.to_string()))])).collect();
                let repair_amount = compound([
                    ("items", valence_nbt::Value::List(valence_nbt::List::Compound(repair_items))),
                    ("repair_amount", valence_nbt::Value::Float(0.0)),
                ]);
                bedrock_components.insert("minecraft:repairable", compound([("repair_items", valence_nbt::Value::List(valence_nbt::List::Compound(vec![repair_amount])))]));
            }
        }
        if let Some(equippable) = components.get(&java::equippable()) {
            if let Some(slot) = wearable_slot(equippable.slot) {
                bedrock_components.insert("minecraft:wearable", compound([
                    ("slot", valence_nbt::Value::String(format!("slot.{slot}"))),
                    ("protection", valence_nbt::Value::Int(options.protection_value())),
                ]));
            }
        }
        let consumable = components.get(&java::consumable());
        if let Some(consumable) = consumable {
            let (animation_name, animation_id) = consume_animation(consumable.animation);
            properties.insert("use_animation", animation_id);
            bedrock_components.insert("minecraft:use_animation", compound([("value", valence_nbt::Value::String(animation_name.to_string()))]));
            let food = components.get(&java::food());
            let mut food_component = valence_nbt::Compound::new();
            food_component.insert("can_always_eat", food.map_or(true, |food| food.can_always_eat) as i8);
            food_component.insert("nutrition", food.map_or(0, |food| food.nutrition));
            food_component.insert("saturation_modifier", food.map_or(0.0, |food| food.saturation));
            food_component.insert("using_converts_to", valence_nbt::Value::Compound(valence_nbt::Compound::new()));
            bedrock_components.insert("minecraft:food", valence_nbt::Value::Compound(food_component));
        }
        if let Some(cooldown) = components.get(&java::use_cooldown()) {
            let mut value = valence_nbt::Compound::new();
            value.insert("category", cooldown.cooldown_group.as_ref().unwrap_or(definition.model()).to_string());
            value.insert("duration", cooldown.seconds);
            bedrock_components.insert("minecraft:cooldown", valence_nbt::Value::Compound(value));
        }
        if let Some(placer) = block_placer {
            let mut value = valence_nbt::Compound::new();
            value.insert("block", placer.block.to_string());
            value.insert("canUseBlockAsIcon", placer.use_block_icon as i8);
            value.insert("use_on", valence_nbt::Value::List(valence_nbt::List::String(Vec::new())));
            bedrock_components.insert("minecraft:block_placer", valence_nbt::Value::Compound(value));
        }
        let chargeable = components.get(&geyser::chargeable());
        if let Some(chargeable) = chargeable {
            properties.insert("frame_count", if chargeable.charge_on_draw { 10i32 } else { 3i32 });
            let ammunition = chargeable.ammunition.iter().map(|identifier| compound([
                ("item", valence_nbt::Value::Compound(compound([("name", valence_nbt::Value::String(identifier.to_string()))]))),
                ("use_offhand", valence_nbt::Value::Byte(1)),
                ("use_in_creative", valence_nbt::Value::Byte(0)),
                ("search_inventory", valence_nbt::Value::Byte(1)),
            ])).collect();
            bedrock_components.insert("minecraft:shooter", compound([
                ("ammunition", valence_nbt::Value::List(valence_nbt::List::Compound(ammunition))),
                ("charge_on_draw", valence_nbt::Value::Byte(chargeable.charge_on_draw as i8)),
                ("max_draw_duration", valence_nbt::Value::Float(chargeable.max_draw_duration)),
                ("scale_power_by_draw_duration", valence_nbt::Value::Byte(1)),
            ]));
        }
        let throwable = components.get(&geyser::throwable());
        if let Some(throwable) = throwable {
            bedrock_components.insert("minecraft:throwable", bool_component(throwable.do_swing_animation));
            add_projectile(&mut bedrock_components);
        } else if components.get(&geyser::projectile()).is_some() {
            add_projectile(&mut bedrock_components);
        }
        if components.get(&geyser::entity_placer()).is_some() {
            bedrock_components.insert("minecraft:entity_placer", compound([
                ("dispense_on", valence_nbt::Value::List(valence_nbt::List::String(Vec::new()))),
                ("entity", valence_nbt::Value::String("minecraft:minecart".to_string())),
                ("use_on", valence_nbt::Value::List(valence_nbt::List::String(Vec::new()))),
            ]));
        }
        let attack_range = components.get(&java::attack_range()).cloned().unwrap_or(java::JavaAttackRange {
            min_reach: 0.0, max_reach: 3.0, min_creative_reach: 0.0, max_creative_reach: 5.0, hitbox_margin: 0.3,
        });
        if let Some(weapon) = components.get(&java::kinetic_weapon()) {
            let mut kinetic = compound([
                ("delay", valence_nbt::Value::Short(weapon.delay_ticks as i16)),
                ("damage_modifier", valence_nbt::Value::Float(0.0)),
                ("damage_multiplier", valence_nbt::Value::Float(1.0)),
            ]);
            add_attack_range(&mut kinetic, &attack_range);
            if let Some(condition) = &weapon.dismount_conditions {
                kinetic.insert("dismount_conditions", compound([
                    ("max_duration", valence_nbt::Value::Short(condition.max_duration_ticks as i16)),
                    ("min_speed", valence_nbt::Value::Float(condition.min_speed)),
                    ("min_relative_speed", valence_nbt::Value::Float(condition.min_relative_speed)),
                ]));
            }
            bedrock_components.insert("minecraft:kinetic_weapon", valence_nbt::Value::Compound(kinetic));
        }
        if components.get(&java::piercing_weapon()).is_some() {
            let mut piercing = valence_nbt::Compound::new();
            add_attack_range(&mut piercing, &attack_range);
            bedrock_components.insert("minecraft:piercing_weapon", valence_nbt::Value::Compound(piercing));
        }
        if let Some(swing) = components.get(&java::swing_animation()) {
            bedrock_components.insert("minecraft:swing_duration", compound([("value", valence_nbt::Value::Float(swing.duration as f32 / 20.0))]));
        }
        if throwable.is_some() || chargeable.is_some() || consumable.is_some() {
            let duration = consumable.map_or(1000.0, |consumable| consumable.consume_seconds);
            let speed_multiplier = components.get(&java::use_effects()).map_or(0.2, |effects| effects.speed_multiplier);
            properties.insert("use_duration", (duration * 20.0) as i32);
            bedrock_components.insert("minecraft:use_modifiers", compound([
                ("movement_modifier", valence_nbt::Value::Float(speed_multiplier)),
                ("use_duration", valence_nbt::Value::Float(duration)),
            ]));
        }
        root.insert("item_properties", valence_nbt::Value::Compound(properties));
        root.insert("components", valence_nbt::Value::Compound(bedrock_components));
        crate::registry::populator::BlockRegistryPopulator::serialize_network_compound(&root)
    }
}

fn compound(entries: impl IntoIterator<Item = (&'static str, valence_nbt::Value)>) -> valence_nbt::Compound {
    valence_nbt::Compound::from_iter(entries.into_iter().map(|(key, value)| (key.to_string(), value)))
}

fn bool_component(value: bool) -> valence_nbt::Compound { compound([("value", valence_nbt::Value::Byte(value as i8))]) }

fn add_digger(properties: &mut valence_nbt::Compound, components: &mut valence_nbt::Compound) {
    let speed = compound([
        ("block", valence_nbt::Value::Compound(compound([
            ("name", valence_nbt::Value::String(String::new())),
            ("states", valence_nbt::Value::Compound(valence_nbt::Compound::new())),
            ("tags", valence_nbt::Value::String("1".to_string())),
        ]))),
        ("speed", valence_nbt::Value::Int(1)),
    ]);
    components.insert("minecraft:digger", compound([
        ("destroy_speeds", valence_nbt::Value::List(valence_nbt::List::Compound(vec![speed]))),
        ("use_efficiency", valence_nbt::Value::Byte(0)),
    ]));
    properties.insert("mining_speed", 1.0f32);
}

fn wearable_slot(slot: java::EquipmentSlot) -> Option<&'static str> {
    Some(match slot { java::EquipmentSlot::Feet => "armor.feet", java::EquipmentSlot::Legs => "armor.legs", java::EquipmentSlot::Chest => "armor.chest", java::EquipmentSlot::Head => "armor.head", java::EquipmentSlot::Body => "armor", java::EquipmentSlot::Saddle => "saddle" })
}

fn consume_animation(animation: java::ConsumeAnimation) -> (&'static str, i32) {
    match animation { java::ConsumeAnimation::None => ("none", 0), java::ConsumeAnimation::Eat => ("eat", 1), java::ConsumeAnimation::Drink => ("drink", 2), java::ConsumeAnimation::Block => ("block", 3), java::ConsumeAnimation::Bow => ("bow", 4), java::ConsumeAnimation::Spear => ("spear", 6), java::ConsumeAnimation::Crossbow => ("crossbow", 9), java::ConsumeAnimation::Spyglass => ("spyglass", 10), java::ConsumeAnimation::Brush => ("brush", 12) }
}

fn add_projectile(components: &mut valence_nbt::Compound) {
    components.insert("minecraft:projectile", compound([("projectile_entity", valence_nbt::Value::String("minecraft:snowball".to_string()))]));
}

fn add_attack_range(component: &mut valence_nbt::Compound, range: &java::JavaAttackRange) {
    component.insert("reach", compound([("min", valence_nbt::Value::Float(range.min_reach)), ("max", valence_nbt::Value::Float(range.max_reach))]));
    component.insert("creative_reach", compound([("min", valence_nbt::Value::Float(range.min_creative_reach)), ("max", valence_nbt::Value::Float(range.max_creative_reach))]));
    component.insert("hitbox_margin", range.hitbox_margin);
}

impl CustomItemDefinitionRegistrar for CustomItemRegistry {
    fn definitions(&self) -> HashMap<Identifier, Vec<Arc<dyn CustomItemDefinition>>> { self.definitions.read().clone() }
    fn non_vanilla_definitions(&self) -> HashMap<Identifier, Vec<Arc<dyn NonVanillaCustomItemDefinition>>> { self.non_vanilla.read().clone() }
    fn register(&self, identifier: Identifier, definition: Arc<dyn CustomItemDefinition>) -> Result<(), String> {
        if identifier.is_vanilla() && definition.model().is_vanilla() && definition.predicates().is_empty() { return Err(format!("custom item {} overrides vanilla model without a predicate", definition.bedrock_identifier())); }
        let mut definitions = self.definitions.write();
        let entries = definitions.entry(identifier).or_default();
        if entries.iter().any(|existing| existing.bedrock_identifier() == definition.bedrock_identifier()) { return Err(format!("duplicate Bedrock custom item identifier {}", definition.bedrock_identifier())); }
        entries.push(definition); Ok(())
    }
    fn register_non_vanilla(&self, definition: Arc<dyn NonVanillaCustomItemDefinition>) -> Result<(), String> {
        if definition.identifier().is_vanilla() || definition.bedrock_identifier().is_vanilla() { return Err("non-vanilla custom items cannot use minecraft namespace".into()); }
        let mut definitions = self.non_vanilla.write();
        if definitions.contains_key(definition.identifier()) || definitions.values().flatten().any(|existing| existing.java_id() == definition.java_id()) { return Err(format!("duplicate non-vanilla custom item {}", definition.identifier())); }
        definitions.insert(definition.identifier().clone(), vec![definition]); Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    struct Context;
    impl geyserite_api::MinecraftPredicateContext for Context {
        fn dimension(&self) -> &Identifier { panic!("definition has no dimension predicate") }
    }
    impl ItemPredicateContext for Context {
        fn count(&self) -> i32 { 1 }
        fn max_stack_size(&self) -> i32 { 64 }
        fn damage(&self) -> i32 { 0 }
        fn max_damage(&self) -> i32 { 0 }
        fn has_fishing_rod_cast(&self) -> bool { false }
        fn unbreakable(&self) -> bool { false }
        fn bundle_fullness(&self) -> f32 { 0.0 }
        fn trim_material(&self) -> Option<&Identifier> { None }
        fn charged_projectiles(&self) -> &[geyserite_api::ChargedProjectile] { &[] }
        fn components(&self) -> &[Identifier] { &[] }
        fn custom_model_data_flag(&self, _: usize) -> bool { false }
        fn custom_model_data_string(&self, _: usize) -> Option<&str> { None }
        fn custom_model_data_float(&self, _: usize) -> f32 { 0.0 }
    }
    #[test]
    fn standalone_v2_file_becomes_registered_component_item() {
        let directory = tempfile::tempdir().unwrap();
        fs::write(directory.path().join("wand.json"), r#"{"format_version":2,"items":{"minecraft:stick":[{"name":"example:wand","model":"example:wand","predicate":{"type":"range_dispatch","property":"custom_model_data","threshold":1},"components":{"minecraft:max_stack_size":1,"minecraft:food":{"nutrition":4,"saturation":2.0}}}]}}"#).unwrap();
        let registry = Arc::new(CustomItemRegistry::default());
        registry.load_from_directory(directory.path(), &GeyserEventBus::new(), 5000);
        let entries = registry.registered();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].bedrock_identifier.to_string(), "example:wand");
        assert!(entries[0].definition.components().key_set().any(|id| id.to_string() == "minecraft:food"));
    }

    #[test]
    fn definitions_have_protocol_local_runtime_ids_and_model_lookup() {
        let directory = tempfile::tempdir().unwrap();
        fs::write(directory.path().join("wand.json"), r#"{"format_version":2,"items":{"minecraft:stick":[{"name":"example:wand","model":"example:wand"}]}}"#).unwrap();
        let registry = Arc::new(CustomItemRegistry::default());
        registry.load_from_directory(directory.path(), &GeyserEventBus::new(), 5000);
        registry.freeze_for_protocol(924, 7000);
        assert_eq!(registry.registered_for_protocol(DEFAULT_BEDROCK_PROTOCOL)[0].runtime_id, 5000);
        assert_eq!(registry.registered_for_protocol(924)[0].runtime_id, 7000);

        let java = Identifier::parse("minecraft:stick").unwrap();
        let model = Identifier::parse("example:wand").unwrap();
        assert!(registry.select_definition_for_model(&java, Some(&model), &Context).is_some());
        assert!(registry.select_definition_for_model(&java, Some(&Identifier::parse("example:other").unwrap()), &Context).is_none());
    }
}
