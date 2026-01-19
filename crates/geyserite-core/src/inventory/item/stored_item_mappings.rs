//! Stored item mappings for easy per-version access
//!
//! Ported from: org/geysermc/geyser/inventory/item/StoredItemMappings.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/inventory/item/StoredItemMappings.java

use crate::item::Items;
use crate::registry::ItemMapping;
use std::collections::HashMap;

/// A class to have easy access to specific item mappings per-version
#[derive(Debug)]
pub struct StoredItemMappings {
    barrier: ItemMapping,
    compass: ItemMapping,
    glass_bottle: ItemMapping,
    milk_bucket: ItemMapping,
    powder_snow_bucket: ItemMapping,
    totem: ItemMapping,
    upgrade_template: ItemMapping,
    wheat: ItemMapping,
    writable_book: ItemMapping,
    written_book: ItemMapping,
}

impl StoredItemMappings {
    /// Creates a new stored item mappings instance
    ///
    /// # Arguments
    /// * `item_mappings` - Map from item identifier to ItemMapping
    ///
    /// # Panics
    /// Panics if any required item is missing from the mappings
    pub fn new(item_mappings: &HashMap<String, ItemMapping>) -> Self {
        Self {
            barrier: Self::load(item_mappings, &Items::BARRIER.java_identifier),
            compass: Self::load(item_mappings, &Items::COMPASS.java_identifier),
            glass_bottle: Self::load(item_mappings, &Items::GLASS_BOTTLE.java_identifier),
            milk_bucket: Self::load(item_mappings, &Items::MILK_BUCKET.java_identifier),
            powder_snow_bucket: Self::load(item_mappings, &Items::POWDER_SNOW_BUCKET.java_identifier),
            totem: Self::load(item_mappings, &Items::TOTEM_OF_UNDYING.java_identifier),
            upgrade_template: Self::load(item_mappings, &Items::NETHERITE_UPGRADE_SMITHING_TEMPLATE.java_identifier),
            wheat: Self::load(item_mappings, &Items::WHEAT.java_identifier),
            writable_book: Self::load(item_mappings, &Items::WRITABLE_BOOK.java_identifier),
            written_book: Self::load(item_mappings, &Items::WRITTEN_BOOK.java_identifier),
        }
    }

    /// Loads an item mapping from the map
    ///
    /// # Arguments
    /// * `item_mappings` - Map from item identifier to ItemMapping
    /// * `identifier` - The item identifier to load
    ///
    /// # Returns
    /// The item mapping
    ///
    /// # Panics
    /// Panics if the item is not found in the mappings
    fn load(item_mappings: &HashMap<String, ItemMapping>, identifier: &str) -> ItemMapping {
        item_mappings
            .get(identifier)
            .cloned()
            .unwrap_or_else(|| panic!("Could not find item {}", identifier))
    }

    /// Returns the barrier item mapping
    pub fn barrier(&self) -> &ItemMapping {
        &self.barrier
    }

    /// Returns the compass item mapping
    pub fn compass(&self) -> &ItemMapping {
        &self.compass
    }

    /// Returns the glass bottle item mapping
    pub fn glass_bottle(&self) -> &ItemMapping {
        &self.glass_bottle
    }

    /// Returns the milk bucket item mapping
    pub fn milk_bucket(&self) -> &ItemMapping {
        &self.milk_bucket
    }

    /// Returns the powder snow bucket item mapping
    pub fn powder_snow_bucket(&self) -> &ItemMapping {
        &self.powder_snow_bucket
    }

    /// Returns the totem item mapping
    pub fn totem(&self) -> &ItemMapping {
        &self.totem
    }

    /// Returns the upgrade template item mapping
    pub fn upgrade_template(&self) -> &ItemMapping {
        &self.upgrade_template
    }

    /// Returns the wheat item mapping
    pub fn wheat(&self) -> &ItemMapping {
        &self.wheat
    }

    /// Returns the writable book item mapping
    pub fn writable_book(&self) -> &ItemMapping {
        &self.writable_book
    }

    /// Returns the written book item mapping
    pub fn written_book(&self) -> &ItemMapping {
        &self.written_book
    }
}
