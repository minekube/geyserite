//! The tags of the server: which blocks, items and other things belong together
//!
//! Ported from: org/geysermc/geyser/session/cache/registry/TagCache.java

use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::OnceLock;

use geyserite_protocol_java::data::ResourceKey;

use crate::item::enchantment::Enchantment;
use crate::registry::java::JavaRegistries;
use crate::session::cache::tags::{EnchantmentTag, Tag};
use crate::util::minecraft_key::with_namespace;

/// The ids in each tag of a registry
pub type Tags = HashMap<ResourceKey, Vec<i32>>;

/// What a server sent, which is the same for all of its players
#[derive(Debug, Default)]
pub struct TagCache {
    /// By the name of the registry
    registries: Vec<(Box<str>, RegistryTags)>,
    /// Follows from the others, so it doesn't count for whether two are the same
    enchantments: OnceLock<EnchantmentTags>,
}

impl PartialEq for TagCache {
    fn eq(&self, other: &Self) -> bool {
        self.registries == other.registries
    }
}

impl Eq for TagCache {}

impl Hash for TagCache {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.registries.hash(state);
    }
}

/// The tags that every enchanted item needs. The server decides how long they are, so nothing is
/// searched for in the lists.
#[derive(Debug)]
pub struct EnchantmentTags {
    /// The place of each enchantment
    pub tooltip_order: HashMap<i32, usize>,
    pub curses: HashSet<i32>,
}

/// Most tags have a few ids, so they share an allocation
#[derive(Debug, Default, PartialEq, Eq, Hash)]
struct RegistryTags {
    /// The names in order, each with the place where its ids end. They start where those of the
    /// name before end.
    names: Box<[(Box<str>, u32)]>,
    ids: Box<[i32]>,
}

impl RegistryTags {
    fn new(tags: Tags, is_sorted: bool) -> Self {
        let mut tags: Vec<_> = tags.into_iter().map(|(tag, ids)| (tag.to_string().into_boxed_str(), ids)).collect();
        tags.sort_unstable();
        let mut all = Vec::with_capacity(tags.iter().map(|(_, ids)| ids.len()).sum());
        let names = tags.into_iter().map(|(tag, mut ids)| {
            if is_sorted {
                ids.sort_unstable();
            }
            all.extend(ids);
            (tag, all.len() as u32)
        });
        Self { names: names.collect(), ids: all.into() }
    }

    fn get(&self, tag: &str) -> Option<&[i32]> {
        let index = self.names.binary_search_by(|(name, _)| (**name).cmp(tag)).ok()?;
        let start = index.checked_sub(1).map_or(0, |before| self.names[before].1);
        Some(&self.ids[start as usize..self.names[index].1 as usize])
    }
}

impl TagCache {
    /// Keeps the tags of the registries that are used here
    pub fn new(tags: HashMap<ResourceKey, Tags>) -> Self {
        let mut registries: Vec<(Box<str>, _)> = Vec::new();
        for (registry, tags) in tags {
            let registry = registry.to_string();
            if !JavaRegistries::is_known(&registry) {
                tracing::debug!("Not loading the tags of {registry}");
                continue;
            }
            // Recipes look for the tag of Bedrock that has the same items
            let is_sorted = registry == JavaRegistries::ITEM.name;
            registries.push((registry.into(), RegistryTags::new(tags, is_sorted)));
        }
        // The same tags have to be equal
        registries.sort_unstable_by(|(one, _), (other, _)| one.cmp(other));
        Self { registries, enchantments: OnceLock::new() }
    }

    /// The ids in a tag, none if the server didn't send it
    pub fn get(&self, registry: &str, tag: &str) -> &[i32] {
        let tags = self.registries.iter().find(|(name, _)| **name == *registry);
        tags.and_then(|(_, tags)| tags.get(&with_namespace(tag))).unwrap_or_default()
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
