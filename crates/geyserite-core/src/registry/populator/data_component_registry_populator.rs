//! The default components of all Java items
//!
//! Ported from: org/geysermc/geyser/registry/populator/DataComponentRegistryPopulator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/populator/DataComponentRegistryPopulator.java
//!
//! What an item has without the server saying so. Some of it depends on registries of the server and
//! is resolved when a player joins.

use std::sync::{LazyLock, OnceLock};

use geyserite_protocol_java::data::{read_data_component_patch, DataComponents};

use super::read_resource;
use crate::item::ResolvableComponent;
use crate::registry::populator::item_id_order::JAVA_ITEM_ID_ORDER;
use crate::registry::r#type::NonVanillaItem;
use crate::tables::Parts;

/// `Registries.DEFAULT_DATA_COMPONENTS`, without the resolvable ones
static TABLE: Parts = Parts::new(include_bytes!("../../../tables/item_components.bin"));

/// The parts of the table
mod part {
    /// For each Java item, which of the values it has
    pub const ITEMS: usize = 0;
    /// The different values, each with its type in front, as Java sends them
    pub const VALUES: usize = 1;
    /// The IDs of the Java items, sorted by their identifiers
    pub const SORTED_ITEMS: usize = 2;
}

/// `Registries.RESOLVABLE_DEFAULT_DATA_COMPONENTS`, by the ID of the Java item
static RESOLVABLE_COMPONENTS: OnceLock<Vec<Vec<ResolvableComponent>>> = OnceLock::new();

pub struct DataComponentRegistryPopulator;

impl DataComponentRegistryPopulator {
    /// Loads those that name an entry of a registry
    ///
    /// Ported from: `DataComponentRegistryPopulator.load`
    pub fn load_resolvable_components() {
        // Like Java, we don't start without them
        assert_eq!(TABLE.parts(part::ITEMS).len(), JAVA_ITEM_ID_ORDER.len(), "the items in tables/item_components.bin");
        RESOLVABLE_COMPONENTS.get_or_init(|| resolvable_components_of_all().unwrap_or_else(|error| panic!("{error}")));
    }
}

/// The components of an item of vanilla that are the same on every server. Most items never appear, so
/// they are only read once somebody asks for them.
///
/// Ported from: `DataComponentRegistryPopulator.load`
fn vanilla_components(java_id: usize) -> Option<&'static DataComponents> {
    static ITEMS: LazyLock<Vec<OnceLock<DataComponents>>> =
        LazyLock::new(|| JAVA_ITEM_ID_ORDER.iter().map(|_| OnceLock::new()).collect());

    let components = ITEMS.get(java_id)?.get_or_init(|| {
        let values = TABLE.parts(part::ITEMS).numbers::<2>(java_id);
        read_values(values.iter().map(|number| TABLE.parts(part::VALUES).at(number)))
    });
    Some(components)
}

/// Reads the values of an item, each with its type in front. All of them at once, so that no room is
/// left for more.
fn read_values<'a>(values: impl ExactSizeIterator<Item = &'a [u8]>) -> DataComponents {
    // So many to add, and none to remove. Up to 127 are written as a single byte.
    let count = i8::try_from(values.len()).expect("an item has fewer components");
    let mut patch = vec![count as u8, 0];
    values.for_each(|value| patch.extend_from_slice(value));
    read_data_component_patch(&mut patch.into()).expect("a test has read all values")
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
    let sorted = TABLE.numbers::<2>(part::SORTED_ITEMS);
    let index = sorted.partition_point(|java_id| JAVA_ITEM_ID_ORDER[java_id] < java_identifier);
    match sorted.get(index).filter(|java_id| JAVA_ITEM_ID_ORDER[*java_id] == java_identifier) {
        Some(java_id) => vanilla_components(java_id),
        None => Some(&NonVanillaItem::by_identifier(java_identifier)?.components),
    }
}

/// See [`default_components_for_item`]
pub fn default_components(java_id: i32) -> Option<&'static DataComponents> {
    vanilla_components(usize::try_from(java_id).ok()?)
        .or_else(|| Some(&NonVanillaItem::by_id(java_id)?.components))
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, HashMap};

    use base64::engine::general_purpose::STANDARD;
    use base64::Engine;
    use geyserite_protocol_java::data::{DataComponentType, EntityType};

    use super::*;
    use crate::tables::making::{self, Distinct};

    /// The components of every Java item as the mappings have them, each with its type in front
    fn components_of_the_mappings() -> Vec<Vec<Vec<u8>>> {
        #[derive(serde::Deserialize)]
        struct Item {
            key: String,
            components: BTreeMap<String, String>,
        }

        let json = read_resource("resources/mappings/item_data_components.json").unwrap();
        let items: Vec<Item> = serde_json::from_slice(&json).unwrap();
        let items: HashMap<_, _> = items.into_iter().map(|item| (item.key, item.components)).collect();
        assert_eq!(items.len(), JAVA_ITEM_ID_ORDER.len());
        let decode = |identifier| items[identifier].values().map(|value| STANDARD.decode(value).unwrap()).collect();
        JAVA_ITEM_ID_ORDER.iter().copied().map(decode).collect()
    }

    #[test]
    fn components_table_fits() {
        let mut different = Distinct::default();
        let items = components_of_the_mappings()
            .into_iter()
            .map(|values| making::numbers::<2>(values.into_iter().map(|value| different.number_of(value))));
        let items = making::parts(items);
        let mut sorted: Vec<_> = (0..JAVA_ITEM_ID_ORDER.len()).collect();
        sorted.sort_unstable_by_key(|java_id| JAVA_ITEM_ID_ORDER[*java_id]);
        // In the order of `part`
        let table = [items, making::parts(different.parts), making::numbers::<2>(sorted)];
        making::check(
            "item_components.bin",
            include_bytes!("../../../tables/item_components.bin"),
            &making::parts(table),
        );
    }

    #[test]
    fn every_item_has_the_components_of_the_mappings() {
        for (java_id, values) in components_of_the_mappings().into_iter().enumerate() {
            let expected = read_values(values.iter().map(Vec::as_slice));
            assert_eq!(expected.len(), values.len());
            assert_eq!(default_components(java_id as i32), Some(&expected));
            assert_eq!(default_components_for_item(JAVA_ITEM_ID_ORDER[java_id]), Some(&expected));
        }
        assert!(default_components(-1).is_none() && default_components_for_item("minecraft:nothing").is_none());
    }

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
