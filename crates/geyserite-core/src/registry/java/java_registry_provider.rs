//! Access to all registries and their tags
//!
//! Ported from: org/geysermc/geyser/registry/java/JavaRegistryKey.java
//! Ported from: org/geysermc/geyser/registry/java/JavaRegistryProvider.java

use std::fmt;
use std::sync::{Arc, LazyLock};

use geyserite_protocol_java::data::HolderSet;

use super::reader::Reader;
use super::{BuiltInJavaRegistries, JavaRegistry, Keys, NetworkedRegistries};
use crate::session::cache::component_cache::ResolvedComponents;
use crate::session::cache::registry::{EnchantmentTags, TagCache};
use crate::session::cache::tags::Tag;
use crate::util::interner::Interned;

/// Names a registry whose values are a `T`. All of them are in `JavaRegistries`.
pub struct JavaRegistryKey<T: 'static> {
    pub name: &'static str,
    pub(super) registry: fn(&JavaRegistryProvider) -> &JavaRegistry<T>,
    /// Reads values that aren't in the registry, which only works if they don't need a key
    pub(super) inline_reader: Option<Reader<T>>,
}

impl<T> JavaRegistryKey<T> {
    pub fn inline_reader(&self) -> Option<Reader<T>> {
        self.inline_reader
    }
}

impl<T> Clone for JavaRegistryKey<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for JavaRegistryKey<T> {}

impl<T> PartialEq for JavaRegistryKey<T> {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
    }
}

impl<T> fmt::Debug for JavaRegistryKey<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Java registry {}", self.name)
    }
}

/// The registries and tags that a server sent, together with the built-in registries.
///
/// This is a snapshot that is cheap to clone. The default one has nothing from a server.
#[derive(Debug, Clone)]
pub struct JavaRegistryProvider {
    pub(super) networked: Arc<NetworkedRegistries>,
    tags: Interned<TagCache>,
}

/// Every session starts with it
static NOTHING_FROM_A_SERVER: LazyLock<JavaRegistryProvider> =
    LazyLock::new(|| JavaRegistryProvider { networked: Arc::default(), tags: Interned::own(TagCache::default()) });

impl Default for JavaRegistryProvider {
    fn default() -> Self {
        NOTHING_FROM_A_SERVER.clone()
    }
}

impl JavaRegistryProvider {
    pub fn with_networked(&self, networked: Arc<NetworkedRegistries>) -> Self {
        Self { networked, tags: self.tags.clone() }
    }

    pub fn with_tags(&self, tags: Interned<TagCache>) -> Self {
        Self { networked: self.networked.clone(), tags }
    }

    /// The default components of the items that depend on these registries
    pub fn resolved_components(&self) -> &ResolvedComponents {
        self.networked.resolved_components.get_or_init(|| ResolvedComponents::new(self))
    }

    pub fn networked(&self) -> &Arc<NetworkedRegistries> {
        &self.networked
    }

    pub fn registry<T>(&self, registry: JavaRegistryKey<T>) -> &JavaRegistry<T> {
        (registry.registry)(self)
    }

    /// The keys of a registry whose name is only known at runtime
    pub fn keys(&self, registry: &str) -> Option<&Keys> {
        BuiltInJavaRegistries::keys(registry).or_else(|| self.networked.keys(registry))
    }

    /// The ids in a tag, none if the server didn't send it
    pub fn raw_tag<T>(&self, tag: &Tag<T>) -> &[i32] {
        self.tags.get(tag.registry.name, &tag.key)
    }

    pub fn enchantment_tags(&self) -> &EnchantmentTags {
        self.tags.enchantments()
    }

    /// The values in a tag
    pub fn tag<T>(&self, tag: &Tag<T>) -> impl Iterator<Item = &T> {
        let registry = self.registry(tag.registry);
        self.raw_tag(tag).iter().filter_map(|id| registry.get(*id))
    }

    pub fn is<T>(&self, tag: &Tag<T>, id: i32) -> bool {
        self.raw_tag(tag).contains(&id)
    }

    /// The ids that a set of the server stands for
    ///
    /// Ported from: `GeyserHolderSet.fromMCPL` and `resolveRawHolders`
    pub fn holders<'a, T>(&'a self, registry: JavaRegistryKey<T>, set: &'a HolderSet) -> &'a [i32] {
        match set {
            HolderSet::Direct(ids) => ids,
            HolderSet::Tag(tag) => self.tags.get(registry.name, tag),
        }
    }

    pub fn is_in_set<T>(&self, registry: JavaRegistryKey<T>, set: &HolderSet, id: i32) -> bool {
        self.holders(registry, set).contains(&id)
    }
}
