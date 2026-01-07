//! Tag cache
//!
//! Ported from: org/geysermc/geyser/session/cache/TagCache.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/TagCache.java
//!
//! Manages information sent from the UpdateTags packet.
//! Stores tags grouped by registry (block, item, etc.) and provides lookup.

use std::collections::HashMap;
use parking_lot::RwLock;

use geyserite_protocol_java::data::ResourceKey;

/// Known registry types
pub mod registry {
    use super::ResourceKey;

    pub fn block() -> ResourceKey {
        ResourceKey::minecraft("block")
    }

    pub fn item() -> ResourceKey {
        ResourceKey::minecraft("item")
    }

    pub fn fluid() -> ResourceKey {
        ResourceKey::minecraft("fluid")
    }

    pub fn entity_type() -> ResourceKey {
        ResourceKey::minecraft("entity_type")
    }

    pub fn game_event() -> ResourceKey {
        ResourceKey::minecraft("game_event")
    }
}

/// Predefined item tags
///
/// Ported from: org/geysermc/geyser/session/cache/tags/ItemTag.java
pub mod item_tags {
    use super::ResourceKey;

    pub fn bundles() -> ResourceKey {
        ResourceKey::minecraft("bundles")
    }

    pub fn wool() -> ResourceKey {
        ResourceKey::minecraft("wool")
    }

    pub fn planks() -> ResourceKey {
        ResourceKey::minecraft("planks")
    }

    pub fn logs() -> ResourceKey {
        ResourceKey::minecraft("logs")
    }

    pub fn signs() -> ResourceKey {
        ResourceKey::minecraft("signs")
    }

    pub fn boats() -> ResourceKey {
        ResourceKey::minecraft("boats")
    }

    pub fn arrows() -> ResourceKey {
        ResourceKey::minecraft("arrows")
    }

    pub fn swords() -> ResourceKey {
        ResourceKey::minecraft("swords")
    }

    pub fn axes() -> ResourceKey {
        ResourceKey::minecraft("axes")
    }

    pub fn pickaxes() -> ResourceKey {
        ResourceKey::minecraft("pickaxes")
    }

    pub fn shovels() -> ResourceKey {
        ResourceKey::minecraft("shovels")
    }

    pub fn hoes() -> ResourceKey {
        ResourceKey::minecraft("hoes")
    }

    pub fn beds() -> ResourceKey {
        ResourceKey::minecraft("beds")
    }

    pub fn banners() -> ResourceKey {
        ResourceKey::minecraft("banners")
    }

    pub fn candles() -> ResourceKey {
        ResourceKey::minecraft("candles")
    }

    pub fn flowers() -> ResourceKey {
        ResourceKey::minecraft("flowers")
    }

    pub fn fishes() -> ResourceKey {
        ResourceKey::minecraft("fishes")
    }

    pub fn shulker_boxes() -> ResourceKey {
        ResourceKey::minecraft("shulker_boxes")
    }

    pub fn skulls() -> ResourceKey {
        ResourceKey::minecraft("skulls")
    }

    pub fn trimmable_armor() -> ResourceKey {
        ResourceKey::minecraft("trimmable_armor")
    }

    pub fn decorated_pot_sherds() -> ResourceKey {
        ResourceKey::minecraft("decorated_pot_sherds")
    }

    pub fn piglin_loved() -> ResourceKey {
        ResourceKey::minecraft("piglin_loved")
    }

    pub fn beacon_payment_items() -> ResourceKey {
        ResourceKey::minecraft("beacon_payment_items")
    }
}

/// Tag cache
///
/// Stores tags from the server, organized by registry and tag name.
/// Each tag contains an array of network IDs that belong to it.
pub struct TagCache {
    /// Tags grouped by registry key, then by tag name
    /// Value is array of network IDs in the tag
    tags: RwLock<HashMap<ResourceKey, HashMap<ResourceKey, Vec<i32>>>>,

    /// Whether to emulate post 1.18 block prediction logic
    /// Set based on whether "convertable_to_mud" block tag exists
    emulate_post_1_18_logic: RwLock<bool>,

    /// Whether to emulate post 1.13 villager logic
    /// Set based on whether "signs" item tag has more than 1 entry
    emulate_post_1_13_logic: RwLock<bool>,
}

impl TagCache {
    /// Create a new tag cache
    pub fn new() -> Self {
        Self {
            tags: RwLock::new(HashMap::new()),
            emulate_post_1_18_logic: RwLock::new(false),
            emulate_post_1_13_logic: RwLock::new(false),
        }
    }

    /// Load tags from a received packet
    ///
    /// This replaces all existing tags with the new data.
    pub fn load_tags(&self, tags: HashMap<ResourceKey, HashMap<ResourceKey, Vec<i32>>>) {
        // Check for version detection hacks before storing
        self.detect_version_logic(&tags);

        *self.tags.write() = tags;
    }

    /// Detect server version based on tag presence/content
    fn detect_version_logic(&self, tags: &HashMap<ResourceKey, HashMap<ResourceKey, Vec<i32>>>) {
        // Check for post 1.18 logic (convertable_to_mud tag exists and is non-empty)
        if let Some(block_tags) = tags.get(&registry::block()) {
            let convertable_to_mud_key = ResourceKey::minecraft("convertable_to_mud");
            let emulate_post_1_18 = block_tags
                .get(&convertable_to_mud_key)
                .map(|v| !v.is_empty())
                .unwrap_or(false);
            *self.emulate_post_1_18_logic.write() = emulate_post_1_18;
        }

        // Check for post 1.13 logic (signs tag has more than 1 entry)
        if let Some(item_tags) = tags.get(&registry::item()) {
            let signs_key = ResourceKey::minecraft("signs");
            let emulate_post_1_13 = item_tags
                .get(&signs_key)
                .map(|v| v.len() > 1)
                .unwrap_or(false);
            *self.emulate_post_1_13_logic.write() = emulate_post_1_13;
        }
    }

    /// Check if a network ID is in a specific tag
    pub fn is_in_tag(&self, registry: &ResourceKey, tag: &ResourceKey, id: i32) -> bool {
        let tags = self.tags.read();
        if let Some(registry_tags) = tags.get(registry) {
            if let Some(entries) = registry_tags.get(tag) {
                return entries.contains(&id);
            }
        }
        false
    }

    /// Get the raw network IDs in a tag
    pub fn get_raw(&self, registry: &ResourceKey, tag: &ResourceKey) -> Vec<i32> {
        let tags = self.tags.read();
        if let Some(registry_tags) = tags.get(registry) {
            if let Some(entries) = registry_tags.get(tag) {
                return entries.clone();
            }
        }
        Vec::new()
    }

    /// Check if a block ID is in a tag
    pub fn is_block_in_tag(&self, tag: &ResourceKey, block_id: i32) -> bool {
        self.is_in_tag(&registry::block(), tag, block_id)
    }

    /// Check if an item ID is in a tag
    pub fn is_item_in_tag(&self, tag: &ResourceKey, item_id: i32) -> bool {
        self.is_in_tag(&registry::item(), tag, item_id)
    }

    /// Check if an item is a bundle
    ///
    /// This uses the "bundles" item tag to determine if an item type is a bundle.
    pub fn is_bundle(&self, item_id: i32) -> bool {
        self.is_item_in_tag(&item_tags::bundles(), item_id)
    }

    /// Check if an item is a shulker box
    pub fn is_shulker_box(&self, item_id: i32) -> bool {
        self.is_item_in_tag(&item_tags::shulker_boxes(), item_id)
    }

    /// Check if an item is a bed
    pub fn is_bed(&self, item_id: i32) -> bool {
        self.is_item_in_tag(&item_tags::beds(), item_id)
    }

    /// Check if an item is a banner
    pub fn is_banner(&self, item_id: i32) -> bool {
        self.is_item_in_tag(&item_tags::banners(), item_id)
    }

    /// Check if an item is a skull
    pub fn is_skull(&self, item_id: i32) -> bool {
        self.is_item_in_tag(&item_tags::skulls(), item_id)
    }

    /// Check if an item is trimmable armor
    pub fn is_trimmable_armor(&self, item_id: i32) -> bool {
        self.is_item_in_tag(&item_tags::trimmable_armor(), item_id)
    }

    /// Check if an item is loved by piglins
    pub fn is_piglin_loved(&self, item_id: i32) -> bool {
        self.is_item_in_tag(&item_tags::piglin_loved(), item_id)
    }

    /// Whether to emulate post 1.18 block prediction logic
    pub fn emulate_post_1_18_logic(&self) -> bool {
        *self.emulate_post_1_18_logic.read()
    }

    /// Whether to emulate post 1.13 villager logic
    pub fn emulate_post_1_13_logic(&self) -> bool {
        *self.emulate_post_1_13_logic.read()
    }
}

impl Default for TagCache {
    fn default() -> Self {
        Self::new()
    }
}
