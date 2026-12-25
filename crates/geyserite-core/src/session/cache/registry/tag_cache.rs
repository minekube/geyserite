//! The tags of the server: which blocks, items and other things belong together
//!
//! Ported from: org/geysermc/geyser/session/cache/registry/TagCache.java

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use geyserite_protocol_java::data::ResourceKey;

use crate::item::enchantment::Enchantment;
use crate::registry::java::JavaRegistries;
use crate::session::cache::tags::{EnchantmentTag, Tag};
use crate::util::minecraft_key::with_namespace;

/// The ids in each tag of a registry
pub type Tags = HashMap<ResourceKey, Vec<i32>>;

#[derive(Debug, Default)]
pub struct TagCache {
    /// By the names of the registry and the tag
    tags: HashMap<String, HashMap<String, Vec<i32>>>,
    enchantments: OnceLock<EnchantmentTags>,
}

/// The tags that every enchanted item needs. The server decides how long they are, so nothing is
/// searched for in the lists.
#[derive(Debug)]
pub struct EnchantmentTags {
    /// The place of each enchantment
    pub tooltip_order: HashMap<i32, usize>,
    pub curses: HashSet<i32>,
}

impl TagCache {
    /// Keeps the tags of the registries that are used here
    pub fn new(tags: HashMap<ResourceKey, Tags>) -> Self {
        let mut known = HashMap::new();
        for (registry, tags) in tags {
            let registry = registry.to_string();
            if !JavaRegistries::is_known(&registry) {
                tracing::debug!("Not loading the tags of {registry}");
                continue;
            }
            // Recipes look for the tag of Bedrock that has the same items
            let is_sorted = registry == JavaRegistries::ITEM.name;
            let tags = tags.into_iter().map(|(tag, mut ids)| {
                if is_sorted {
                    ids.sort_unstable();
                }
                (tag.to_string(), ids)
            });
            known.insert(registry, tags.collect());
        }
        Self { tags: known, enchantments: OnceLock::new() }
    }

    /// The ids in a tag, none if the server didn't send it
    pub fn get(&self, registry: &str, tag: &str) -> &[i32] {
        let tags = self.tags.get(registry).and_then(|tags| tags.get(&*with_namespace(tag)));
        tags.map_or(&[], Vec::as_slice)
    }

    pub fn enchantments(&self) -> &EnchantmentTags {
        self.enchantments.get_or_init(|| {
            let ids = |tag: &Tag<Enchantment>| self.get(tag.registry.name, &tag.key);
            let mut tooltip_order = HashMap::new();
            for (place, id) in ids(&EnchantmentTag::TOOLTIP_ORDER).iter().enumerate() {
                // The first place counts
                tooltip_order.entry(*id).or_insert(place);
            }
            EnchantmentTags { tooltip_order, curses: ids(&EnchantmentTag::CURSE).iter().copied().collect() }
        })
    }
}
