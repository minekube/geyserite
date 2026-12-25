//! Tag cache
//!
//! Ported from: org/geysermc/geyser/session/cache/TagCache.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/TagCache.java
//!
//! Manages information sent from the UpdateTags packet.
//! Stores tags grouped by registry (block, item, etc.) and provides lookup.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};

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
    emulate_post_1_18_logic: AtomicBool,

    /// Whether to emulate post 1.13 villager logic
    /// Set based on whether "signs" item tag has more than 1 entry
    emulate_post_1_13_logic: AtomicBool,
}

impl TagCache {
    /// Create a new tag cache
    pub fn new() -> Self {
        Self {
            tags: RwLock::new(HashMap::new()),
            emulate_post_1_18_logic: AtomicBool::new(true),
            emulate_post_1_13_logic: AtomicBool::new(true),
        }
    }

    /// Load tags from a received packet
    ///
    /// This replaces all existing tags with the new data.
    pub fn load_tags(&self, mut tags: HashMap<ResourceKey, HashMap<ResourceKey, Vec<i32>>>) {
        // Check for version detection hacks before storing
        self.detect_version_logic(&tags);

        // The recipe book compares the items of a tag with sorted lists
        for items in tags.get_mut(&registry::item()).into_iter().flat_map(HashMap::values_mut) {
            items.sort_unstable();
        }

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
            self.emulate_post_1_18_logic.store(emulate_post_1_18, Ordering::Release);
        }

        // Check for post 1.13 logic (signs tag has more than 1 entry)
        if let Some(item_tags) = tags.get(&registry::item()) {
            let signs_key = ResourceKey::minecraft("signs");
            let emulate_post_1_13 = item_tags
                .get(&signs_key)
                .map(|v| v.len() > 1)
                .unwrap_or(false);
            self.emulate_post_1_13_logic.store(emulate_post_1_13, Ordering::Release);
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
        self.is_item_in_tag(&ResourceKey::minecraft("bundles"), item_id)
    }

    /// Check if an item is a banner
    pub fn is_banner(&self, item_id: i32) -> bool {
        self.is_item_in_tag(&ResourceKey::minecraft("banners"), item_id)
    }

    /// Whether to emulate post 1.18 block prediction logic
    pub fn emulate_post_1_18_logic(&self) -> bool {
        self.emulate_post_1_18_logic.load(Ordering::Acquire)
    }

    /// Whether to emulate post 1.13 villager logic
    pub fn emulate_post_1_13_logic(&self) -> bool {
        self.emulate_post_1_13_logic.load(Ordering::Acquire)
    }
}

impl Default for TagCache {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tags(registry: ResourceKey, tag: &str, ids: Vec<i32>) -> HashMap<ResourceKey, HashMap<ResourceKey, Vec<i32>>> {
        HashMap::from([(registry, HashMap::from([(ResourceKey::minecraft(tag), ids)]))])
    }

    #[test]
    fn servers_count_as_new_until_their_tags_say_otherwise() {
        let cache = TagCache::new();
        assert!(cache.emulate_post_1_18_logic() && cache.emulate_post_1_13_logic());

        cache.load_tags(tags(registry::block(), "convertable_to_mud", Vec::new()));
        assert!(!cache.emulate_post_1_18_logic() && cache.emulate_post_1_13_logic());

        cache.load_tags(tags(registry::item(), "signs", vec![7]));
        assert!(!cache.emulate_post_1_13_logic());
    }

    #[test]
    fn only_item_tags_are_sorted_and_old_tags_are_forgotten() {
        let cache = TagCache::new();
        cache.load_tags(tags(registry::block(), "wool", vec![3, 1, 2]));
        assert_eq!(cache.get_raw(&registry::block(), &ResourceKey::minecraft("wool")), [3, 1, 2]);

        cache.load_tags(tags(registry::item(), "wool", vec![3, 1, 2]));
        assert_eq!(cache.get_raw(&registry::item(), &ResourceKey::minecraft("wool")), [1, 2, 3]);
        assert!(cache.get_raw(&registry::block(), &ResourceKey::minecraft("wool")).is_empty());
    }
}
