//! The tags of the server: which blocks, items and other things belong together
//!
//! Ported from: org/geysermc/geyser/session/cache/TagCache.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/TagCache.java

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};

use geyserite_protocol_java::data::{HolderSet, ResourceKey};
use parking_lot::RwLock;

pub mod registry {
    use super::ResourceKey;

    pub fn block() -> ResourceKey {
        ResourceKey::minecraft("block")
    }

    pub fn item() -> ResourceKey {
        ResourceKey::minecraft("item")
    }

    pub fn entity_type() -> ResourceKey {
        ResourceKey::minecraft("entity_type")
    }
}

/// The network ids in each tag of a registry
type Tags = HashMap<ResourceKey, Vec<i32>>;

pub struct TagCache {
    tags: RwLock<HashMap<ResourceKey, Tags>>,
    /// Whether the server predicts blocks like versions since 1.18
    emulate_post_1_18_logic: AtomicBool,
    /// Whether the server trades like versions since 1.13
    emulate_post_1_13_logic: AtomicBool,
}

impl TagCache {
    pub fn new() -> Self {
        Self {
            tags: RwLock::default(),
            emulate_post_1_18_logic: AtomicBool::new(true),
            emulate_post_1_13_logic: AtomicBool::new(true),
        }
    }

    /// Replaces all tags.
    pub fn load_tags(&self, mut tags: HashMap<ResourceKey, Tags>) {
        // Proxies for old servers send only the tags that the old version had, which tells the
        // version apart
        let count = |tags: &Tags, tag| tags.get(&ResourceKey::minecraft(tag)).map_or(0, Vec::len);
        if let Some(blocks) = tags.get(&registry::block()) {
            let emulate = count(blocks, "convertable_to_mud") != 0;
            self.emulate_post_1_18_logic.store(emulate, Ordering::Release);
        }
        if let Some(items) = tags.get_mut(&registry::item()) {
            let emulate = count(items, "signs") > 1;
            self.emulate_post_1_13_logic.store(emulate, Ordering::Release);
            // Recipes look for the tag of Bedrock that has the same items
            items.values_mut().for_each(|items| items.sort_unstable());
        }
        *self.tags.write() = tags;
    }

    pub fn is_in_tag(&self, registry: &ResourceKey, tag: &ResourceKey, id: i32) -> bool {
        let tags = self.tags.read();
        tags.get(registry).and_then(|tags| tags.get(tag)).is_some_and(|ids| ids.contains(&id))
    }

    /// The network ids in a tag, none if the server didn't send it
    pub fn get_raw(&self, registry: &ResourceKey, tag: &ResourceKey) -> Vec<i32> {
        let tags = self.tags.read();
        tags.get(registry).and_then(|tags| tags.get(tag)).cloned().unwrap_or_default()
    }

    /// The items of a set, none if it is a tag that the server didn't send
    pub fn items_in(&self, items: &HolderSet) -> Vec<i32> {
        match items {
            HolderSet::Direct(items) => items.clone(),
            HolderSet::Tag(tag) => self.get_raw(&registry::item(), &ResourceKey::parse(tag)),
        }
    }

    pub fn is_item_in(&self, items: &HolderSet, item_id: i32) -> bool {
        match items {
            HolderSet::Direct(items) => items.contains(&item_id),
            HolderSet::Tag(tag) => self.is_item_in_tag(&ResourceKey::parse(tag), item_id),
        }
    }

    pub fn is_block_in_tag(&self, tag: &ResourceKey, block_id: i32) -> bool {
        self.is_in_tag(&registry::block(), tag, block_id)
    }

    pub fn is_item_in_tag(&self, tag: &ResourceKey, item_id: i32) -> bool {
        self.is_in_tag(&registry::item(), tag, item_id)
    }

    pub fn is_bundle(&self, item_id: i32) -> bool {
        self.is_item_in_tag(&ResourceKey::minecraft("bundles"), item_id)
    }

    pub fn is_banner(&self, item_id: i32) -> bool {
        self.is_item_in_tag(&ResourceKey::minecraft("banners"), item_id)
    }

    pub fn emulate_post_1_18_logic(&self) -> bool {
        self.emulate_post_1_18_logic.load(Ordering::Acquire)
    }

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

    fn tags(registry: ResourceKey, tag: &str, ids: &[i32]) -> HashMap<ResourceKey, Tags> {
        HashMap::from([(registry, HashMap::from([(ResourceKey::minecraft(tag), ids.to_vec())]))])
    }

    #[test]
    fn items_are_sorted_and_other_registries_are_not() {
        let cache = TagCache::new();
        let tag = ResourceKey::minecraft("signs");
        cache.load_tags(tags(registry::item(), "signs", &[7, 3, 5]));
        assert_eq!(cache.get_raw(&registry::item(), &tag), [3, 5, 7]);
        assert!(cache.is_item_in_tag(&tag, 5) && !cache.is_block_in_tag(&tag, 5));

        cache.load_tags(tags(registry::block(), "signs", &[7, 3, 5]));
        assert_eq!(cache.get_raw(&registry::block(), &tag), [7, 3, 5]);
        assert!(cache.get_raw(&registry::item(), &tag).is_empty());
    }

    #[test]
    fn tags_tell_old_servers_apart() {
        let cache = TagCache::new();
        assert!(cache.emulate_post_1_13_logic() && cache.emulate_post_1_18_logic());

        // Before 1.14 there was one sign, before 1.19 there was no mud
        cache.load_tags(tags(registry::item(), "signs", &[1]));
        assert!(!cache.emulate_post_1_13_logic() && cache.emulate_post_1_18_logic());
        cache.load_tags(tags(registry::block(), "wool", &[1]));
        assert!(!cache.emulate_post_1_18_logic());
        cache.load_tags(tags(registry::block(), "convertable_to_mud", &[1]));
        assert!(cache.emulate_post_1_18_logic());
    }
}
