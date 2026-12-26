//! Item registries - manages item mappings between Java and Bedrock
//!
//! Ported from: org/geysermc/geyser/registry/Registries.java (item-related)
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/Registries.java
//!
//! The items of a Bedrock version are only put together for the first player who has it.

use std::sync::{Arc, LazyLock, OnceLock};

use parking_lot::RwLock;

use super::populator::custom_content;
use super::populator::custom_item::CustomItemRegistry;
use super::populator::PALETTES;
use super::{BlockRegistries, ItemMappings, DEFAULT_BEDROCK_PROTOCOL};
use crate::config::GameplayConfig;
use crate::geyser::Geyser;

/// Item registries holder
///
/// Based on item-related registries in Java's Registries class
pub struct ItemRegistries;

/// What the items are made of, and those that were needed so far
#[derive(Default)]
struct Items {
    java_only: Vec<&'static str>,
    /// `None` if custom content is turned off
    custom_items: Option<Arc<CustomItemRegistry>>,
    versions: [OnceLock<Arc<ItemMappings>>; PALETTES.len()],
}

static ITEMS: LazyLock<RwLock<Arc<Items>>> = LazyLock::new(RwLock::default);

/// Items that Bedrock has nothing for without custom content
///
/// Ported from: `alwaysJavaOnlyItems` in `ItemRegistryPopulator`, without the ones of every config
fn java_only(config: &GameplayConfig) -> Vec<&'static str> {
    match (config.enable_custom_content, config.enable_integrated_pack) {
        (true, _) => vec![],
        (false, true) => vec!["minecraft:furnace_minecart"],
        (false, false) => {
            vec!["minecraft:furnace_minecart", "minecraft:test_block", "minecraft:test_instance_block"]
        }
    }
}

impl ItemRegistries {
    /// Which of [`PALETTES`] a protocol version uses. Versions before the first one use that too.
    pub(crate) fn version(protocol_version: i32) -> usize {
        PALETTES.partition_point(|(_, first)| *first <= protocol_version).saturating_sub(1)
    }

    /// Get item mappings for a specific protocol version, `None` before the blocks were loaded
    ///
    /// Based on ITEMS in Java. All sessions of a version share its mappings and creative items.
    pub fn get_mappings(protocol_version: i32) -> Option<Arc<ItemMappings>> {
        // Without the lock while they are made
        let items = Arc::clone(&ITEMS.read());
        let version = Self::version(protocol_version);
        if let Some(mappings) = items.versions[version].get() {
            return Some(Arc::clone(mappings));
        }
        let vanilla = items.vanilla(version)?;
        let mappings = items.versions[version]
            .get_or_init(|| Arc::new(items.with_custom_items(vanilla, version, false)));
        Some(Arc::clone(mappings))
    }

    /// Get item mappings for the default protocol version
    pub fn get_default_mappings() -> Option<Arc<ItemMappings>> {
        Self::get_mappings(DEFAULT_BEDROCK_PROTOCOL)
    }

    /// Remembers which items Bedrock doesn't have with this config
    pub fn load() {
        let java_only = java_only(&Geyser::current_config().gameplay);
        *ITEMS.write() = Arc::new(Items { java_only, ..Items::default() });
    }

    /// Adds the custom items, and the items of the custom blocks. All blocks have to be loaded before.
    ///
    /// Problems with an item are the same for every Bedrock version. So that they are found at the
    /// start, the items of the newest version are put together now.
    pub fn set_custom_items(custom_items: Arc<CustomItemRegistry>) {
        let java_only = ITEMS.read().java_only.clone();
        let items = Items { java_only, custom_items: Some(custom_items), ..Items::default() };
        let version = PALETTES.len() - 1;
        if let Some(vanilla) = items.vanilla(version) {
            let mappings = Arc::new(items.with_custom_items(vanilla, version, true));
            items.versions[version].get_or_init(|| mappings);
        }
        *ITEMS.write() = Arc::new(items);
    }

    /// The items without any custom ones
    #[cfg(test)]
    pub(crate) fn vanilla(protocol_version: i32) -> ItemMappings {
        super::Registries::load();
        ITEMS.read().vanilla(Self::version(protocol_version)).unwrap()
    }
}

impl Items {
    fn vanilla(&self, version: usize) -> Option<ItemMappings> {
        let blocks = BlockRegistries::get_mappings(PALETTES[version].1)?;
        Some(ItemMappings::new(version, blocks, &self.java_only))
    }

    fn with_custom_items(&self, mut mappings: ItemMappings, version: usize, is_first: bool) -> ItemMappings {
        if let Some(custom_items) = &self.custom_items {
            custom_content::add_to(&mut mappings, custom_items, PALETTES[version].1, is_first);
        }
        mappings
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_without_a_counterpart_depend_on_the_config() {
        let count = |custom_content, integrated_pack| {
            java_only(&GameplayConfig {
                enable_custom_content: custom_content,
                enable_integrated_pack: integrated_pack,
                ..Default::default()
            })
            .len()
        };
        assert_eq!((count(true, true), count(false, true), count(false, false)), (0, 1, 3));

        let mappings = ItemRegistries::vanilla(DEFAULT_BEDROCK_PROTOCOL);
        let name = |mappings: &ItemMappings, name| mappings.get_by_identifier(name).unwrap().translation_string;
        assert_eq!(name(&mappings, "minecraft:tipped_arrow"), Some("item.minecraft.tipped_arrow"));
        let [cart, block] = ["minecraft:furnace_minecart", "minecraft:test_block"];
        assert_eq!((name(&mappings, cart), name(&mappings, block)), (None, None));

        let blocks = BlockRegistries::get_default_mappings().unwrap();
        let mappings = ItemMappings::new(PALETTES.len() - 1, blocks, &[cart, block]);
        assert_eq!(name(&mappings, cart), Some("item.minecraft.furnace_minecart"));
        assert_eq!(name(&mappings, block), Some("block.minecraft.test_block"));
    }

    #[test]
    fn every_protocol_version_has_a_palette() {
        assert_eq!(ItemRegistries::version(0), 0);
        for (index, (_, protocol)) in PALETTES.into_iter().enumerate() {
            assert_eq!(ItemRegistries::version(protocol), index);
            assert_eq!(ItemRegistries::version(protocol + 1), index);
        }
    }
}
