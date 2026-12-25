//! The default components of all Java items
//!
//! Ported from: org/geysermc/geyser/registry/populator/DataComponentRegistryPopulator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/populator/DataComponentRegistryPopulator.java
//!
//! What an item has without the server saying so. Some of it depends on registries of the server and
//! is resolved when a player joins.

use std::{collections::HashMap, sync::OnceLock};

use base64::Engine;
use bytes::Bytes;
use geyserite_protocol_java::data::{read_data_component_patch, DataComponents};

use super::read_resource;
use crate::item::ResolvableComponent;
use crate::registry::populator::item_id_order::JAVA_ITEM_ID_ORDER;
use crate::registry::r#type::NonVanillaItem;

/// `Registries.DEFAULT_DATA_COMPONENTS`, by Java identifier
static DEFAULT_COMPONENTS: OnceLock<HashMap<String, DataComponents>> = OnceLock::new();
/// `Registries.RESOLVABLE_DEFAULT_DATA_COMPONENTS`, by the ID of the Java item
static RESOLVABLE_COMPONENTS: OnceLock<Vec<Vec<ResolvableComponent>>> = OnceLock::new();

pub struct DataComponentRegistryPopulator;

impl DataComponentRegistryPopulator {
    /// Loads the components that are the same on every server
    ///
    /// Ported from: `DataComponentRegistryPopulator.load`
    pub fn populate() {
        // Like Java, we don't start without them
        DEFAULT_COMPONENTS.get_or_init(|| default_components_of_all().unwrap_or_else(|error| panic!("{error}")));
    }

    /// Loads those that name an entry of a registry
    ///
    /// Ported from: `DataComponentRegistryPopulator.load`
    pub fn load_resolvable_components() {
        RESOLVABLE_COMPONENTS.get_or_init(|| resolvable_components_of_all().unwrap_or_else(|error| panic!("{error}")));
    }
}

fn default_components_of_all() -> Result<HashMap<String, DataComponents>, String> {
    #[derive(serde::Deserialize)]
    struct Item {
        key: String,
        components: HashMap<String, String>,
    }

    let path = "resources/mappings/item_data_components.json";
    let items: Vec<Item> = serde_json::from_slice(&read_resource(path)?)
        .map_err(|error| format!("Bad {path}: {error}"))?;
    items
        .into_iter()
        .map(|Item { key, components }| {
            let mut all = DataComponents::new();
            for (component, encoded) in components {
                let bad = |error| format!("Bad {component} of {key} in {path}: {error}");
                let encoded = base64::engine::general_purpose::STANDARD
                    .decode(encoded)
                    .map_err(|error| bad(error.to_string()))?;
                // One component to add, none to remove
                let patch = [&[1, 0], &encoded[..]].concat();
                read_data_component_patch(&mut Bytes::from(patch))
                    .map_err(|error| bad(error.to_string()))?
                    .apply_patch_to(&mut all);
            }
            Ok((key, all))
        })
        .collect()
}

fn resolvable_components_of_all() -> Result<Vec<Vec<ResolvableComponent>>, String> {
    #[derive(serde::Deserialize)]
    struct Items {
        value: Vec<Vec<serde_json::Value>>,
    }

    let path = "resources/mappings/resolvable_item_data_components.json";
    let items: Items = serde_json::from_slice(&read_resource(path)?)
        .map_err(|error| format!("Bad {path}: {error}"))?;
    let parse = |item: Vec<_>| item.into_iter().map(ResolvableComponent::parse).collect();
    items
        .value
        .into_iter()
        .map(parse)
        .collect::<Result<_, String>>()
        .map_err(|error| format!("Bad {path}: {error}"))
}

pub fn resolvable_components(java_id: i32) -> &'static [ResolvableComponent] {
    let components = RESOLVABLE_COMPONENTS.get();
    components
        .and_then(|components| components.get(usize::try_from(java_id).ok()?))
        .or_else(|| Some(&NonVanillaItem::by_id(java_id)?.resolvable_components))
        .map_or(&[], Vec::as_slice)
}

pub fn default_components_for_item(java_identifier: &str) -> Option<&'static DataComponents> {
    let vanilla = DEFAULT_COMPONENTS.get().and_then(|components| components.get(java_identifier));
    vanilla.or_else(|| Some(&NonVanillaItem::by_identifier(java_identifier)?.components))
}

/// See [`default_components_for_item`]
pub fn default_components(java_id: i32) -> Option<&'static DataComponents> {
    match JAVA_ITEM_ID_ORDER.get(usize::try_from(java_id).ok()?) {
        Some(identifier) => default_components_for_item(identifier),
        None => Some(&NonVanillaItem::by_id(java_id)?.components),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use geyserite_protocol_java::data::{DataComponentType, EntityType};

    #[test]
    fn items_have_their_resolvable_components() {
        DataComponentRegistryPopulator::load_resolvable_components();
        let components = |item: &str| {
            let id = JAVA_ITEM_ID_ORDER.iter().position(|it| *it == format!("minecraft:{item}"));
            let components = resolvable_components(id.unwrap() as i32);
            components.iter().map(ResolvableComponent::component).collect::<Vec<_>>()
        };
        assert_eq!(components("redstone"), [DataComponentType::ProvidesTrimMaterial]);
        assert_eq!(components("blue_egg"), [DataComponentType::ChickenVariant]);
        assert_eq!(components("wooden_spear"), [DataComponentType::DamageType]);
        assert_eq!(components("music_disc_13"), [DataComponentType::JukeboxPlayable]);
        assert_eq!(components("goat_horn"), [DataComponentType::Instrument]);
        assert_eq!(components("iron_shovel"), [DataComponentType::BlockTransformer]);
        assert_eq!(components("angler_pottery_sherd"), [DataComponentType::ProvidesPotteryPattern]);
        assert_eq!(components("dirt"), []);
        assert!(resolvable_components(-1).is_empty());
        assert_eq!(RESOLVABLE_COMPONENTS.get().unwrap().len(), JAVA_ITEM_ID_ORDER.len());
    }

    #[test]
    fn test_static_defaults_are_identifier_keyed_and_typed() {
        DataComponentRegistryPopulator::populate();

        let sword = default_components_for_item("minecraft:diamond_sword")
            .expect("there are diamond_sword defaults");
        assert_eq!(
            sword.get_int(DataComponentType::MaxStackSize),
            Some(1)
        );
        assert_eq!(
            sword.get_int(DataComponentType::MaxDamage),
            Some(1561)
        );

        let redstone = default_components_for_item("minecraft:redstone")
            .expect("there are redstone defaults");
        assert!(redstone.get_provides_trim_material().is_some());

        let ender_pearl = default_components_for_item("minecraft:ender_pearl")
            .expect("there are ender_pearl defaults");
        assert!(matches!(
            ender_pearl.get(DataComponentType::UseCooldown),
            Some(geyserite_protocol_java::data::DataComponentValue::UseCooldown(
                geyserite_protocol_java::data::UseCooldown {
                    seconds,
                    cooldown_group: None,
                }
            )) if *seconds == 1.0
        ));

        let carpet = default_components_for_item("minecraft:white_carpet")
            .expect("there are white_carpet defaults");
        let equippable = carpet
            .get_equippable()
            .expect("white carpet's equippable default must be typed");
        assert_eq!(
            equippable.slot,
            geyserite_protocol_java::data::EquipmentSlot::Body
        );
        assert!(!equippable.equip_on_interact);
        assert!(equippable.can_be_sheared);
        assert!(matches!(
            &equippable.allowed_entities,
            Some(geyserite_protocol_java::data::HolderSet::Direct(ids))
                if ids == &[EntityType::Llama as i32, EntityType::TraderLlama as i32]
        ));
    }
}
