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
use bedrock_protocol_rs::packet::{ItemDefinition, ItemVersion};
use parking_lot::RwLock;
use geyserite_protocol_java::data::{DataComponentType, DataComponentValue};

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
    /// The protocol palette's vanilla mapping. Java carries this through
    /// `CustomItemContext`; its Bedrock identity decides the compatibility components below.
    vanilla_mapping: Option<VanillaItemMapping>,
}

#[derive(Clone)]
struct VanillaItemMapping {
    bedrock_identifier: String,
    first_block_runtime_id: i32,
    is_entity_placer: bool,
}

impl RegisteredCustomItem {
    /// Java creates a CustomItemContext before registering each palette-local definition. That
    /// context converts the patch, applies it to vanilla defaults, and rejects invalid
    /// combinations. This has to happen after Registries has loaded the default component table,
    /// rather than validating only the explicit API patch at file-read time.
    pub fn new(
        java_identifier: Identifier,
        runtime_id: i32,
        definition: Arc<dyn CustomItemDefinition>,
        vanilla: Option<&crate::registry::ItemMapping>,
    ) -> Result<Self, String> {
        validate_vanilla_component_patch(&java_identifier, &definition)?;
        Ok(Self {
            java_identifier,
            bedrock_identifier: definition.bedrock_identifier().clone(),
            runtime_id,
            definition,
            vanilla_mapping: vanilla.map(|mapping| VanillaItemMapping {
                bedrock_identifier: mapping.bedrock_identifier.clone(),
                first_block_runtime_id: mapping.default_block_state_id,
                is_entity_placer: mapping.is_entity_placer,
            }),
        })
    }

    /// What the client has to know about it
    pub fn bedrock_definition(&self, protocol_version: i32) -> ItemDefinition {
        ItemDefinition {
            identifier: self.bedrock_identifier.to_string(),
            runtime_id: self.runtime_id as i16,
            component_based: true,
            version: ItemVersion::DataDriven,
            component_data: CustomItemRegistry::bedrock_component_data(self, protocol_version),
        }
    }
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
        let mappings = crate::registry::ItemRegistries::get_mappings(protocol_version);
        // Always in the same order, as this is also the one of the creative inventory
        let definitions = self.definitions.read();
        let mut definitions: Vec<_> = definitions.iter().collect();
        definitions.sort_by_cached_key(|(java_identifier, _)| java_identifier.to_string());
        for (java_identifier, definitions) in definitions {
            let vanilla = mappings
                .as_ref()
                .and_then(|mappings| mappings.get_by_identifier(&java_identifier.to_string()));
            for definition in definitions {
                let item = RegisteredCustomItem::new(java_identifier.clone(), next, definition.clone(), vanilla);
                match item {
                    Ok(item) => {
                        if seen_bedrock.insert(item.bedrock_identifier.clone()) {
                            entries.push(item);
                            next += 1;
                        }
                    }
                    Err(error) => tracing::error!(
                        custom_item = %definition.bedrock_identifier(),
                        %error,
                        "Not registering custom item definition"
                    ),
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
    pub fn bedrock_component_data(registered: &RegisteredCustomItem, protocol_version: i32) -> Vec<u8> {
        let mut root = valence_nbt::Compound::new();
        root.insert("name", registered.bedrock_identifier.to_string());
        root.insert("id", registered.runtime_id);
        let definition = &registered.definition;
        let components = definition.components();
        let mut properties = valence_nbt::Compound::new();
        let mut bedrock_components = valence_nbt::Compound::new();

        properties.insert("allow_off_hand", definition.bedrock_options().allow_offhand() as i8);
        properties.insert("hand_equipped", definition.bedrock_options().display_handheld() as i8);
        // `CustomItemContext` applies a vanilla override's patch to the Java item's defaults.
        // In particular, an untouched diamond sword must retain max stack size 1 and durability
        // even though neither value appears in the custom mapping JSON.
        let bedrock_stack_size = effective_int_component(
            registered,
            &java::max_stack_size(),
            DataComponentType::MaxStackSize,
            1,
        )
        .min(crate::item::BEDROCK_MAX_STACK_SIZE);
        properties.insert("max_stack_size", bedrock_stack_size);
        // Before 1.26.30, `minecraft:wearable` overrides this component, leaving equippable
        // items unstackable (MCPE-176931) - only send it from that version onward.
        // Ported from: `CustomItemRegistryPopulator.setupBasicItemInfo` (Geyser@5da8f379b).
        const MAX_STACK_SIZE_COMPONENT_PROTOCOL: i32 = 1001;
        if protocol_version >= MAX_STACK_SIZE_COMPONENT_PROTOCOL {
            bedrock_components.insert(
                "minecraft:max_stack_size",
                compound([("value", valence_nbt::Value::Byte(bedrock_stack_size as i8))]),
            );
        }
        // Java uses the palette's `GeyserMappingItem` before any API component. In particular,
        // remapped vanilla items must inherit their *Bedrock* identity rather than their Java
        // identifier.
        let vanilla_block_placer = registered.vanilla_mapping.as_ref().and_then(|mapping| {
            let block = if matches!(mapping.bedrock_identifier.as_str(), "minecraft:fire_charge" | "minecraft:flint_and_steel") {
                Identifier::parse("minecraft:fire").ok()
            } else if mapping.first_block_runtime_id != 0 {
                Identifier::parse(&mapping.bedrock_identifier).ok()
            } else {
                None
            };
            block.map(|block| geyser::GeyserBlockPlacer::new(block, false))
        });
        // A block placer specified on the definition wins over the one derived from the vanilla
        // mapping (Geyser@5da8f379b - previously the vanilla-derived placer always won).
        let block_placer = components.get(&geyser::block_placer()).or(vanilla_block_placer.as_ref());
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
        let max_damage = effective_int_component(
            registered,
            &java::max_damage(),
            DataComponentType::MaxDamage,
            0,
        );
        if max_damage > 0 {
            let mut chance = valence_nbt::Compound::new();
            chance.insert("max", 1i32);
            chance.insert("min", 1i32);
            let mut durability = valence_nbt::Compound::new();
            durability.insert("damage_chance", valence_nbt::Value::Compound(chance));
            durability.insert("max_durability", max_damage);
            bedrock_components.insert("minecraft:durability", valence_nbt::Value::Compound(durability));
        }
        add_digger(&mut properties, &mut bedrock_components);
        if let Some(value) = components.get(&geyser::attack_damage()) {
            properties.insert("damage", *value);
            bedrock_components.insert("minecraft:damage", valence_nbt::Value::Compound(valence_nbt::Compound::from_iter([("value".to_string(), valence_nbt::Value::Byte(*value as i8))])));
        }
        let enchantable = components.get(&java::enchantable()).copied().or_else(|| effective_default_value(registered, definition.as_ref(), java::enchantable().identifier(), DataComponentType::Enchantable).and_then(|value| match value { DataComponentValue::Int(value) => Some(*value), _ => None }));
        if let Some(value) = enchantable.filter(|value| *value > 0) {
            properties.insert("enchantable_slot", "all");
            properties.insert("enchantable_value", value);
            bedrock_components.insert("minecraft:enchantable", valence_nbt::Value::Compound(valence_nbt::Compound::from_iter([("slot".to_string(), valence_nbt::Value::String("all".to_string())), ("value".to_string(), valence_nbt::Value::Byte(value as i8))])));
        }
        let glint = components.get(&java::enchantment_glint_override()).copied().or_else(|| match effective_default_value(registered, definition.as_ref(), java::enchantment_glint_override().identifier(), DataComponentType::EnchantmentGlintOverride) { Some(DataComponentValue::Bool(value)) => Some(*value), _ => None });
        if let Some(value) = glint {
            properties.insert("foil", value as i8);
            bedrock_components.insert("minecraft:glint", valence_nbt::Value::Compound(valence_nbt::Compound::from_iter([("value".to_string(), valence_nbt::Value::Byte(value as i8))])));
        }
        if let Some(tool) = components.get(&java::tool()) {
            properties.insert("can_destroy_in_creative", tool.can_destroy_blocks_in_creative as i8);
            bedrock_components.insert("minecraft:can_destroy_in_creative", bool_component(tool.can_destroy_blocks_in_creative));
        } else {
            let can_destroy = match effective_default_value(registered, definition.as_ref(), java::tool().identifier(), DataComponentType::Tool) { Some(DataComponentValue::Tool(tool)) => tool.can_destroy_blocks_in_creative, _ => true };
            properties.insert("can_destroy_in_creative", can_destroy as i8);
            bedrock_components.insert("minecraft:can_destroy_in_creative", bool_component(can_destroy));
        }
        // Ported from: `CustomItemRegistryPopulator.computeRepairableProperties` (Geyser@5da8f379b).
        // Previously built an explicit list of Java item identifiers passed straight to Bedrock
        // (which didn't work for holder sets using a tag, and never actually let items be
        // repaired - see "Allow custom items with repairable to be repaired", Geyser#6505). Now
        // uses a `tags` marker instead: TODO upstream to only allow repair by the same Java item
        // (not Bedrock item) and repair materials, which needs mapping item tags this port
        // doesn't have yet either.
        if components.get(&java::repairable()).is_some() {
            let repair_amount = compound([
                ("items", valence_nbt::Value::List(valence_nbt::List::Compound(vec![compound([
                    ("tags", valence_nbt::Value::String("1".to_string())),
                ])]))),
                ("repair_amount", valence_nbt::Value::Float(1.0)),
            ]);
            bedrock_components.insert("minecraft:repairable", compound([("repair_items", valence_nbt::Value::List(valence_nbt::List::Compound(vec![repair_amount])))]));
        }
        if let Some(slot) = effective_equippable_slot(registered) {
            if let Some(slot_name) = wearable_slot(slot) {
                bedrock_components.insert("minecraft:wearable", compound([
                    ("slot", valence_nbt::Value::String(format!("slot.{slot_name}"))),
                    ("protection", valence_nbt::Value::Int(protection_value(options, registered, slot))),
                ]));
            }
        }
        // Java synthesizes a long spear consumable for an unpatched trident so Bedrock renders
        // the third-person charging animation. This happens after gathered data components,
        // exactly like `CustomItemRegistryPopulator.createComponentNbt`.
        let vanilla_consumable = registered.vanilla_mapping.as_ref()
            .is_some_and(|mapping| mapping.bedrock_identifier == "minecraft:trident")
            .then(|| java::JavaConsumable {
                consume_seconds: 1000.0,
                animation: java::ConsumeAnimation::Spear,
            });
        let default_consumable = match effective_default_value(registered, definition.as_ref(), java::consumable().identifier(), DataComponentType::Consumable) { Some(DataComponentValue::Consumable(value)) => java_consumable_from_protocol(value), _ => None };
        let consumable = components.get(&java::consumable()).or(default_consumable.as_ref()).or(vanilla_consumable.as_ref());
        if let Some(consumable) = consumable {
            let (animation_name, animation_id) = consume_animation(consumable.animation);
            properties.insert("use_animation", animation_id);
            bedrock_components.insert("minecraft:use_animation", compound([("value", valence_nbt::Value::String(animation_name.to_string()))]));
            let default_food = match effective_default_value(registered, definition.as_ref(), java::food().identifier(), DataComponentType::Food) { Some(DataComponentValue::Food(value)) => Some(value), _ => None };
            let food = components.get(&java::food());
            let mut food_component = valence_nbt::Compound::new();
            food_component.insert("can_always_eat", food.map_or_else(|| default_food.map_or(true, |food| food.can_always_eat), |food| food.can_always_eat) as i8);
            food_component.insert("nutrition", food.map_or_else(|| default_food.map_or(0, |food| food.nutrition), |food| food.nutrition));
            food_component.insert("saturation_modifier", food.map_or_else(|| default_food.map_or(0.0, |food| food.saturation), |food| food.saturation));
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
        // These are Geyser-side compatibility components, not Java data components. Java
        // derives them from the vanilla Bedrock mapping before consulting an API override.
        let vanilla_chargeable = match registered.vanilla_mapping.as_ref().map(|mapping| mapping.bedrock_identifier.as_str()) {
            Some("minecraft:bow") => Some(geyser::GeyserChargeable::new(
                1.0,
                false,
                vec![Identifier::parse("minecraft:arrow").expect("vanilla identifier")],
            ).expect("valid vanilla bow chargeable")),
            Some("minecraft:crossbow") => Some(geyser::GeyserChargeable::new(
                0.0,
                true,
                vec![Identifier::parse("minecraft:arrow").expect("vanilla identifier")],
            ).expect("valid vanilla crossbow chargeable")),
            _ => None,
        };
        let chargeable = components.get(&geyser::chargeable()).or(vanilla_chargeable.as_ref());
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
        let vanilla_throwable = matches!(
            registered.vanilla_mapping.as_ref().map(|mapping| mapping.bedrock_identifier.as_str()),
            Some("minecraft:experience_bottle")
                | Some("minecraft:egg")
                | Some("minecraft:ender_pearl")
                | Some("minecraft:ender_eye")
                | Some("minecraft:lingering_potion")
                | Some("minecraft:snowball")
                | Some("minecraft:splash_potion")
        ).then(|| geyser::GeyserThrowableComponent::new(true));
        let throwable = components.get(&geyser::throwable()).or(vanilla_throwable.as_ref());
        if let Some(throwable) = throwable {
            bedrock_components.insert("minecraft:throwable", bool_component(throwable.do_swing_animation));
            add_projectile(&mut bedrock_components);
        } else if components.get(&geyser::projectile()).is_some() {
            add_projectile(&mut bedrock_components);
        }
        if registered.vanilla_mapping.as_ref().is_some_and(|mapping| mapping.is_entity_placer)
            || components.get(&geyser::entity_placer()).is_some() {
            bedrock_components.insert("minecraft:entity_placer", compound([
                ("dispense_on", valence_nbt::Value::List(valence_nbt::List::String(Vec::new()))),
                ("entity", valence_nbt::Value::String("minecraft:minecart".to_string())),
                ("use_on", valence_nbt::Value::List(valence_nbt::List::String(Vec::new()))),
            ]));
        }
        let attack_range = components.get(&java::attack_range()).cloned().or_else(|| match effective_default_value(registered, definition.as_ref(), java::attack_range().identifier(), DataComponentType::AttackRange) {
            Some(DataComponentValue::AttackRange(value)) => java::JavaAttackRange::new(value.min_reach, value.max_reach, value.min_creative_reach, value.max_creative_reach, value.hitbox_margin).ok(),
            _ => None,
        }).unwrap_or(java::JavaAttackRange {
            min_reach: 0.0, max_reach: 3.0, min_creative_reach: 0.0, max_creative_reach: 5.0, hitbox_margin: 0.3,
        });
        let default_kinetic = match effective_default_value(registered, definition.as_ref(), java::kinetic_weapon().identifier(), DataComponentType::KineticWeapon) {
            Some(DataComponentValue::KineticWeapon(value)) => java::JavaKineticWeapon::new(
                value.delay_ticks,
                value.dismount_conditions.as_ref().map(|condition| java::JavaKineticWeaponCondition {
                    max_duration_ticks: condition.max_duration_ticks,
                    min_speed: condition.min_speed,
                    min_relative_speed: condition.min_relative_speed,
                }),
            ).ok(),
            _ => None,
        };
        if let Some(weapon) = components.get(&java::kinetic_weapon()).or(default_kinetic.as_ref()) {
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
        let has_default_piercing = effective_default_value(registered, definition.as_ref(), java::piercing_weapon().identifier(), DataComponentType::PiercingWeapon).is_some();
        if components.get(&java::piercing_weapon()).is_some() || has_default_piercing {
            let mut piercing = valence_nbt::Compound::new();
            add_attack_range(&mut piercing, &attack_range);
            bedrock_components.insert("minecraft:piercing_weapon", valence_nbt::Value::Compound(piercing));
        }
        let default_swing = match effective_default_value(registered, definition.as_ref(), java::swing_animation().identifier(), DataComponentType::SwingAnimation) {
            Some(DataComponentValue::SwingAnimation(value)) => java::JavaSwingAnimation::new(value.duration).ok(),
            _ => None,
        };
        if let Some(swing) = components.get(&java::swing_animation()).or(default_swing.as_ref()) {
            bedrock_components.insert("minecraft:swing_duration", compound([("value", valence_nbt::Value::Float(swing.duration as f32 / 20.0))]));
        }
        if throwable.is_some() || chargeable.is_some() || consumable.is_some() {
            let duration = consumable.map_or(1000.0, |consumable| consumable.consume_seconds);
            let speed_multiplier = components.get(&java::use_effects()).map(|effects| effects.speed_multiplier).or_else(|| match effective_default_value(registered, definition.as_ref(), java::use_effects().identifier(), DataComponentType::UseEffects) { Some(DataComponentValue::UseEffects(effects)) => Some(effects.speed_multiplier), _ => None }).unwrap_or(0.2);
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

/// Looks up a component after Java's `Item.gatherComponents(defaults, patch)` merge. API
/// values are the converted patch's explicit values; identifier-keyed protocol defaults supply
/// the vanilla base; removals deliberately suppress both.
fn effective_int_component(
    registered: &RegisteredCustomItem,
    api_component: &geyserite_api::item::custom::v2::component::ItemDataComponent<i32>,
    protocol_component: DataComponentType,
    fallback: i32,
) -> i32 {
    let definition = &registered.definition;
    if definition
        .removed_components()
        .contains(api_component.identifier())
    {
        return fallback;
    }
    definition
        .components()
        .get(api_component)
        .copied()
        .or_else(|| {
            crate::registry::populator::data_component_registry_populator::default_components_for_item(
                &registered.java_identifier.to_string(),
            )
            .and_then(|components| components.get_int(protocol_component))
        })
        .unwrap_or(fallback)
}

fn effective_default_value<'a>(
    registered: &RegisteredCustomItem,
    definition: &dyn CustomItemDefinition,
    api_identifier: &Identifier,
    protocol_component: DataComponentType,
) -> Option<&'a DataComponentValue> {
    if definition.removed_components().contains(api_identifier) {
        return None;
    }
    crate::registry::populator::data_component_registry_populator::default_components_for_item(
        &registered.java_identifier.to_string(),
    )?.get(protocol_component)
}

fn java_consumable_from_protocol(value: &geyserite_protocol_java::data::Consumable) -> Option<java::JavaConsumable> {
    let animation = match value.animation {
        0 => java::ConsumeAnimation::None,
        1 => java::ConsumeAnimation::Eat,
        2 => java::ConsumeAnimation::Drink,
        3 => java::ConsumeAnimation::Block,
        4 => java::ConsumeAnimation::Bow,
        6 => java::ConsumeAnimation::Crossbow,
        7 => java::ConsumeAnimation::Spyglass,
        9 => java::ConsumeAnimation::Brush,
        11 => java::ConsumeAnimation::Spear,
        // Java's TRIDENT/TOOT_HORN/BUNDLE animations are not API v2 values. They don't produce
        // a Bedrock use-animation entry, matching the Java converter's map lookup.
        _ => return None,
    };
    java::JavaConsumable::new(value.consume_seconds, animation).ok()
}

fn effective_equippable_slot(registered: &RegisteredCustomItem) -> Option<java::EquipmentSlot> {
    let definition = &registered.definition;
    let api_component = java::equippable();
    if definition.removed_components().contains(api_component.identifier()) {
        return None;
    }
    if let Some(equippable) = definition.components().get(&api_component) {
        return Some(equippable.slot);
    }
    let slot = crate::registry::populator::data_component_registry_populator::default_components_for_item(
        &registered.java_identifier.to_string(),
    )?.get_equippable()?.slot;
    Some(match slot {
        geyserite_protocol_java::data::EquipmentSlot::Boots => java::EquipmentSlot::Feet,
        geyserite_protocol_java::data::EquipmentSlot::Leggings => java::EquipmentSlot::Legs,
        geyserite_protocol_java::data::EquipmentSlot::Chestplate => java::EquipmentSlot::Chest,
        geyserite_protocol_java::data::EquipmentSlot::Helmet => java::EquipmentSlot::Head,
        geyserite_protocol_java::data::EquipmentSlot::Body => java::EquipmentSlot::Body,
        geyserite_protocol_java::data::EquipmentSlot::Saddle => java::EquipmentSlot::Saddle,
        geyserite_protocol_java::data::EquipmentSlot::MainHand | geyserite_protocol_java::data::EquipmentSlot::OffHand => return None,
    })
}

/// Rust equivalent of Java's `ComponentConverters.convertComponentPatch` plus
/// `CustomItemContext.checkComponents` for a vanilla override. The API builder prevents an
/// ordinary add/remove conflict, but a provider-backed definition is public API and therefore
/// still needs this registration-time guard.
fn validate_vanilla_component_patch(
    java_identifier: &Identifier,
    definition: &Arc<dyn CustomItemDefinition>,
) -> Result<(), String> {
    let additions = definition.components();
    let removals = definition.removed_components();
    if let Some(component) = additions
        .key_set()
        .find(|component| removals.contains(*component))
    {
        return Err(format!(
            "Component {component} was present both in the components to add and the components to remove"
        ));
    }

    let value_from_defaults = |kind| {
        crate::registry::populator::data_component_registry_populator::default_components_for_item(
            &java_identifier.to_string(),
        )
        .and_then(|components| components.get(kind))
        .and_then(|value| match value {
            DataComponentValue::Int(value) => Some(*value),
            _ => None,
        })
    };
    let max_stack_size_id = java::max_stack_size().identifier().clone();
    let max_damage_id = java::max_damage().identifier().clone();
    let stack_size = if removals.contains(&max_stack_size_id) {
        0
    } else {
        additions
            .get(&java::max_stack_size())
            .copied()
            .or_else(|| value_from_defaults(DataComponentType::MaxStackSize))
            .unwrap_or(0)
    };
    let max_damage = if removals.contains(&max_damage_id) {
        0
    } else {
        additions
            .get(&java::max_damage())
            .copied()
            .or_else(|| value_from_defaults(DataComponentType::MaxDamage))
            .unwrap_or(0)
    };

    // Java warns (rather than rejects) stackable equippables. The warning is emitted only on
    // the first palette pass there; this registry is shared by all palettes, so log once when
    // its first protocol freezes and retain the definition.
    let equippable_id = java::equippable().identifier().clone();
    let has_equippable = !removals.contains(&equippable_id)
        && (additions.get(&java::equippable()).is_some()
            || crate::registry::populator::data_component_registry_populator::default_components_for_item(
                &java_identifier.to_string(),
            )
            .and_then(|components| components.get_equippable())
            .is_some());
    if has_equippable && stack_size > 1 {
        tracing::warn!(
            custom_item = %definition.bedrock_identifier(),
            stack_size,
            "Bedrock does not support stackable equippable custom items"
        );
    } else if stack_size > crate::item::BEDROCK_MAX_STACK_SIZE {
        // Ported from upstream commit 38fa094ce: custom items with a Java stack size above
        // Bedrock's max get clamped (see `bedrock_component_data`'s `max_stack_size` insertion),
        // but that's silent otherwise, so warn about it here.
        tracing::warn!(
            custom_item = %definition.bedrock_identifier(),
            stack_size,
            max = crate::item::BEDROCK_MAX_STACK_SIZE,
            "Bedrock doesn't support stack sizes above the max; custom item will be clamped"
        );
    } else if stack_size > 1 && max_damage > 0 {
        return Err("Stack size must be 1 when max damage is above 0".to_owned());
    }
    Ok(())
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

/// Ported from: `GeyserCustomItemBedrockOptions.protectionValue(CustomItemContext)` (upstream
/// commit 172a66e26). When a custom item overriding a vanilla one doesn't explicitly set a
/// protection value, Bedrock's armor display value is computed by summing the vanilla item's
/// own `ATTRIBUTE_MODIFIERS` entries that add to the `ARMOR` attribute for this equipment slot
/// (or `ANY` slot). `slot` is always an armor slot here (`effective_equippable_slot` already
/// filters out `MainHand`/`OffHand`, which never reach the "minecraft:wearable" component this
/// feeds), so Java's additional `HAND` slot-group special case is unreachable and omitted.
fn protection_value(
    options: &dyn geyserite_api::item::custom::v2::CustomItemBedrockOptions,
    registered: &RegisteredCustomItem,
    slot: java::EquipmentSlot,
) -> i32 {
    use geyserite_protocol_java::data::EquipmentSlotGroup;

    if let Some(explicit) = options.explicit_protection_value() {
        return explicit;
    }
    let Some(_vanilla_mapping) = registered.vanilla_mapping.as_ref() else {
        return options.protection_value();
    };
    let Some(DataComponentValue::AttributeModifiers(modifiers)) =
        crate::registry::populator::data_component_registry_populator::default_components_for_item(
            &registered.java_identifier.to_string(),
        )
        .and_then(|components| components.get(DataComponentType::AttributeModifiers))
    else {
        return options.protection_value();
    };

    let slot_group = match slot {
        java::EquipmentSlot::Feet => EquipmentSlotGroup::Feet,
        java::EquipmentSlot::Legs => EquipmentSlotGroup::Legs,
        java::EquipmentSlot::Chest => EquipmentSlotGroup::Chest,
        java::EquipmentSlot::Head => EquipmentSlotGroup::Head,
        java::EquipmentSlot::Body => EquipmentSlotGroup::Body,
        java::EquipmentSlot::Saddle => EquipmentSlotGroup::Saddle,
    };

    sum_armor_attribute_modifiers(modifiers, slot_group)
}

/// Pure part of [`protection_value`]'s computation, split out for unit testing without needing
/// the data-component registry populated: sums every `ARMOR` attribute modifier in `modifiers`
/// that applies (via `ADD` operation) to `slot_group` or to `EquipmentSlotGroup::Any`.
fn sum_armor_attribute_modifiers(
    modifiers: &geyserite_protocol_java::data::ItemAttributeModifiers,
    slot_group: geyserite_protocol_java::data::EquipmentSlotGroup,
) -> i32 {
    use geyserite_protocol_java::data::{AttributeModifierOperation, AttributeType, EquipmentSlotGroup};

    modifiers
        .modifiers
        .iter()
        .filter(|entry| {
            entry.attribute == AttributeType::Armor as i32
                && (entry.slot == EquipmentSlotGroup::Any || entry.slot == slot_group)
                && entry.operation == AttributeModifierOperation::Add
        })
        .map(|entry| entry.amount)
        .sum::<f64>() as i32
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
        // Ported from `CustomItemRegistryPopulator.validateVanillaOverride`: this is a warning,
        // not a rejection - Java still registers the item. `BuiltInMappings::is_registering()`
        // suppresses it for Geyser's own built-ins (e.g. `furnace_minecart`, which legitimately
        // overrides its own vanilla model unconditionally).
        if *definition.model() == identifier
            && definition.predicates().is_empty()
            && !crate::registry::mappings::built_in_mappings::BuiltInMappings::is_registering()
        {
            tracing::warn!(
                "Custom item {} overrides the vanilla item model {} without additional predicates!",
                definition.bedrock_identifier(),
                identifier,
            );
        }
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
    use geyserite_api::CustomItemDefinitionBuilder;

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

    #[test]
    fn vanilla_defaults_participate_in_component_validation_and_nbt() {
        // The Java context patches the custom definition over this item's real defaults. A
        // diamond sword is damageable by default, so increasing its stack size is invalid even
        // though its mapping does not explicitly mention max_damage.
        crate::registry::populator::DataComponentRegistryPopulator::populate();
        let registry = Arc::new(CustomItemRegistry::default());
        let sword = Identifier::parse("minecraft:diamond_sword").unwrap();
        let mut invalid = crate::item::custom_v2::GeyserCustomItemDefinitionBuilder::new(
            Identifier::parse("example:stacked_sword").unwrap(),
            Identifier::parse("example:stacked_sword").unwrap(),
        );
        geyserite_api::add_component(&mut invalid, &java::max_stack_size(), 2).unwrap();
        registry.register(sword.clone(), Box::new(invalid).build().unwrap()).unwrap();
        registry.freeze_for_protocol(DEFAULT_BEDROCK_PROTOCOL, 5000);
        assert!(registry.registered().is_empty());

        let registry = Arc::new(CustomItemRegistry::default());
        let valid = crate::item::custom_v2::GeyserCustomItemDefinitionBuilder::new(
            Identifier::parse("example:sword").unwrap(),
            Identifier::parse("example:sword").unwrap(),
        );
        registry.register(sword, Box::new(valid).build().unwrap()).unwrap();
        registry.freeze_for_protocol(DEFAULT_BEDROCK_PROTOCOL, 5000);
        let data = CustomItemRegistry::bedrock_component_data(&registry.registered()[0], DEFAULT_BEDROCK_PROTOCOL);
        assert!(data.windows(b"max_durability".len()).any(|window| window == b"max_durability"));
        assert!(data.windows(b"minecraft:swing_duration".len()).any(|window| window == b"minecraft:swing_duration"));
    }

    #[test]
    fn palette_mapping_context_drives_vanilla_placer_components() {
        // This registers through the same versioned `ItemRegistries` production boundary used
        // by standalone startup, then freezes a custom-item definition against that palette.
        // The Java item name intentionally differs from its Bedrock mapping to prove the NBT
        // fallback follows `GeyserMappingItem`, not guessed identifier names.
        let protocol = 123_456;
        let mut mappings = crate::translator::item::ItemMappings::new();
        mappings.add(crate::registry::ItemMapping {
            java_id: 1,
            bedrock_runtime_id: 12,
            java_identifier: "minecraft:test_placer".to_string(),
            bedrock_identifier: "minecraft:remapped_placer".to_string(),
            stack_size: 64,
            is_block: true,
            is_entity_placer: true,
            bedrock_block_runtime_id: None,
            default_block_state_id: 1,
            bedrock_data: 0,
        });
        crate::registry::ItemRegistries::items().register(protocol, Arc::new(mappings));

        let registry = Arc::new(CustomItemRegistry::default());
        let definition = crate::item::custom_v2::GeyserCustomItemDefinitionBuilder::new(
            Identifier::parse("example:placer").unwrap(),
            Identifier::parse("example:placer").unwrap(),
        );
        registry.register(Identifier::parse("minecraft:test_placer").unwrap(), Box::new(definition).build().unwrap()).unwrap();
        registry.freeze_for_protocol(protocol, 9000);

        let entry = registry.registered_for_protocol(protocol).pop().unwrap();
        let data = CustomItemRegistry::bedrock_component_data(&entry, protocol);
        assert!(data.windows(b"minecraft:block_placer".len()).any(|window| window == b"minecraft:block_placer"));
        assert!(data.windows(b"minecraft:remapped_placer".len()).any(|window| window == b"minecraft:remapped_placer"));
        assert!(data.windows(b"minecraft:entity_placer".len()).any(|window| window == b"minecraft:entity_placer"));
    }

    /// Minimal `CustomItemDefinition` for tests that need a component set without going through
    /// `CustomItemDefinitionBuilder`'s vanilla/non-vanilla component validation.
    struct MockCustomItemDefinition {
        bedrock_identifier: Identifier,
        model: Identifier,
        components: geyserite_api::item::custom::v2::component::ItemDataComponentMap,
    }
    impl CustomItemDefinition for MockCustomItemDefinition {
        fn bedrock_identifier(&self) -> &Identifier { &self.bedrock_identifier }
        fn display_name(&self) -> &str { "mock" }
        fn model(&self) -> &Identifier { &self.model }
        fn icon(&self) -> String { "mock".to_string() }
        fn predicates(&self) -> &[geyserite_api::ItemPredicateRef] { &[] }
        fn predicate_strategy(&self) -> PredicateStrategy { PredicateStrategy::And }
        fn priority(&self) -> i32 { 0 }
        fn bedrock_options(&self) -> &dyn geyserite_api::item::custom::v2::CustomItemBedrockOptions {
            static OPTIONS: std::sync::OnceLock<Arc<dyn geyserite_api::item::custom::v2::CustomItemBedrockOptions>> = std::sync::OnceLock::new();
            OPTIONS.get_or_init(|| {
                use geyserite_api::item::custom::v2::CustomItemBedrockOptionsBuilder as _;
                Box::new(crate::item::custom_v2::GeyserCustomItemBedrockOptionsBuilder::default()).build()
            }).as_ref()
        }
        fn components(&self) -> &geyserite_api::item::custom::v2::component::ItemDataComponentMap { &self.components }
        fn removed_components(&self) -> &[Identifier] { &[] }
    }

    /// Regression test for Geyser@5da8f379b: a block placer explicitly set on the custom item
    /// definition must win over the one derived from the vanilla mapping (previously the vanilla
    /// mapping's placer always won, so a custom item could never override it).
    #[test]
    fn definition_block_placer_wins_over_vanilla_mapping() {
        let mut components = geyserite_api::item::custom::v2::component::ItemDataComponentMap::new();
        components.insert(
            &geyser::block_placer(),
            geyser::GeyserBlockPlacer { block: Identifier::parse("minecraft:explicit_block").unwrap(), use_block_icon: false },
        ).unwrap();
        let definition: Arc<dyn CustomItemDefinition> = Arc::new(MockCustomItemDefinition {
            bedrock_identifier: Identifier::parse("geysermc:explicit_placer").unwrap(),
            model: Identifier::parse("example:explicit_placer").unwrap(),
            components,
        });

        let registered = RegisteredCustomItem {
            java_identifier: Identifier::parse("minecraft:test_placer").unwrap(),
            bedrock_identifier: definition.bedrock_identifier().clone(),
            runtime_id: 9000,
            definition,
            vanilla_mapping: Some(VanillaItemMapping {
                bedrock_identifier: "minecraft:remapped_placer".to_string(),
                first_block_runtime_id: 1,
                is_entity_placer: false,
            }),
        };

        let data = CustomItemRegistry::bedrock_component_data(&registered, DEFAULT_BEDROCK_PROTOCOL);
        assert!(data.windows(b"minecraft:explicit_block".len()).any(|window| window == b"minecraft:explicit_block"));
        assert!(!data.windows(b"minecraft:remapped_placer".len()).any(|window| window == b"minecraft:remapped_placer"));
    }

    /// Regression test for Geyser@5da8f379b's `computeRepairableProperties` rewrite: the
    /// `minecraft:repairable` component now uses a `tags` marker with `repair_amount: 1.0`,
    /// not an explicit Java item list with `repair_amount: 0.0` (which never let items repair).
    #[test]
    fn repairable_uses_simplified_tags_marker() {
        let registry = Arc::new(CustomItemRegistry::default());
        let mut definition = crate::item::custom_v2::GeyserCustomItemDefinitionBuilder::new(
            Identifier::parse("example:repairable_item").unwrap(),
            Identifier::parse("example:repairable_item").unwrap(),
        );
        geyserite_api::add_component(
            &mut definition,
            &java::repairable(),
            java::JavaRepairable { items: geyserite_api::util::Holders::of(Identifier::parse("minecraft:iron_ingot").unwrap()) },
        )
        .unwrap();
        registry.register(Identifier::parse("example:repairable_item").unwrap(), Box::new(definition).build().unwrap()).unwrap();
        registry.freeze_for_protocol(DEFAULT_BEDROCK_PROTOCOL, 5000);

        let data = CustomItemRegistry::bedrock_component_data(&registry.registered()[0], DEFAULT_BEDROCK_PROTOCOL);
        let text = String::from_utf8_lossy(&data);
        assert!(text.contains("repairable"));
        assert!(text.contains("tags"));
    }

    /// Regression test for Geyser@5da8f379b (MCPE-176931 fix): the `minecraft:max_stack_size`
    /// component must only be sent from Bedrock protocol 1001 (26.30) onward - sending it to
    /// older clients breaks `minecraft:wearable` items.
    #[test]
    fn max_stack_size_component_gated_by_protocol() {
        let registry = Arc::new(CustomItemRegistry::default());
        let definition = crate::item::custom_v2::GeyserCustomItemDefinitionBuilder::new(
            Identifier::parse("example:stack_gate").unwrap(),
            Identifier::parse("example:stack_gate").unwrap(),
        );
        registry.register(Identifier::parse("example:stack_gate").unwrap(), Box::new(definition).build().unwrap()).unwrap();
        registry.freeze_for_protocol(924, 5000);

        let entry = &registry.registered_for_protocol(924)[0];
        let pre_1001 = CustomItemRegistry::bedrock_component_data(entry, 924);
        assert!(!pre_1001.windows(b"minecraft:max_stack_size".len()).any(|window| window == b"minecraft:max_stack_size"));

        let post_1001 = CustomItemRegistry::bedrock_component_data(entry, 1001);
        assert!(post_1001.windows(b"minecraft:max_stack_size".len()).any(|window| window == b"minecraft:max_stack_size"));
    }

    /// Regression test for upstream commit 172a66e26 ("Update for changes in the
    /// mappings-generator datagen-rewrite"): a vanilla item's `ARMOR` attribute modifiers must
    /// sum correctly per equipment slot, matching
    /// `GeyserCustomItemBedrockOptions.protectionValue(CustomItemContext)`'s stream filter/sum.
    #[test]
    fn test_sum_armor_attribute_modifiers_matches_java_filter() {
        use geyserite_protocol_java::data::{
            AttributeModifierDisplay, AttributeModifierOperation, AttributeType, EquipmentSlotGroup,
            ItemAttributeModifierEntry, ItemAttributeModifiers,
        };

        fn entry(
            attribute: AttributeType,
            amount: f64,
            operation: AttributeModifierOperation,
            slot: EquipmentSlotGroup,
        ) -> ItemAttributeModifierEntry {
            ItemAttributeModifierEntry {
                attribute: attribute as i32,
                id: "test".to_string(),
                amount,
                operation,
                slot,
                display: AttributeModifierDisplay::Default,
            }
        }

        // Diamond leggings: ARMOR +6, ADD, LEGS - the real vanilla values.
        let diamond_leggings = ItemAttributeModifiers {
            modifiers: vec![entry(
                AttributeType::Armor,
                6.0,
                AttributeModifierOperation::Add,
                EquipmentSlotGroup::Legs,
            )],
        };
        assert_eq!(
            sum_armor_attribute_modifiers(&diamond_leggings, EquipmentSlotGroup::Legs),
            6
        );
        // Wrong slot: doesn't apply.
        assert_eq!(
            sum_armor_attribute_modifiers(&diamond_leggings, EquipmentSlotGroup::Feet),
            0
        );

        // ANY slot always applies, regardless of the requested slot group.
        let any_slot = ItemAttributeModifiers {
            modifiers: vec![entry(
                AttributeType::Armor,
                2.0,
                AttributeModifierOperation::Add,
                EquipmentSlotGroup::Any,
            )],
        };
        assert_eq!(sum_armor_attribute_modifiers(&any_slot, EquipmentSlotGroup::Head), 2);

        // Non-ARMOR attributes and non-ADD operations must be excluded, matching Java's filter.
        let mixed = ItemAttributeModifiers {
            modifiers: vec![
                entry(AttributeType::Armor, 3.0, AttributeModifierOperation::Add, EquipmentSlotGroup::Chest),
                entry(AttributeType::ArmorToughness, 5.0, AttributeModifierOperation::Add, EquipmentSlotGroup::Chest),
                entry(AttributeType::Armor, 100.0, AttributeModifierOperation::AddMultipliedBase, EquipmentSlotGroup::Chest),
            ],
        };
        assert_eq!(sum_armor_attribute_modifiers(&mixed, EquipmentSlotGroup::Chest), 3);
    }

    #[test]
    fn test_explicit_protection_value_distinguishes_unset_from_zero() {
        use geyserite_api::item::custom::v2::CustomItemBedrockOptionsBuilder;

        let unset = Box::new(crate::item::custom_v2::GeyserCustomItemBedrockOptionsBuilder::default()).build();
        assert_eq!(unset.explicit_protection_value(), None);
        assert_eq!(unset.protection_value(), 0);

        let mut builder = crate::item::custom_v2::GeyserCustomItemBedrockOptionsBuilder::default();
        builder.protection_value(0);
        let explicit_zero = Box::new(builder).build();
        assert_eq!(explicit_zero.explicit_protection_value(), Some(0));

        let mut builder = crate::item::custom_v2::GeyserCustomItemBedrockOptionsBuilder::default();
        builder.protection_value(4);
        let explicit_four = Box::new(builder).build();
        assert_eq!(explicit_four.explicit_protection_value(), Some(4));
        assert_eq!(explicit_four.protection_value(), 4);
    }
}
