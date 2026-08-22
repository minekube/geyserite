//! Holder set for registry elements
//!
//! Ported from: org/geysermc/geyser/session/cache/tags/GeyserHolderSet.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/tags/GeyserHolderSet.java

use geyserite_api::util::Identifier;
use nbtx::Value as NbtValue;

use super::super::registry::{JavaRegistryKey, Tag};

/// Similar to vanilla Minecraft's HolderSets, stores either a tag, a list of IDs, or a list of inline elements.
///
/// HolderSets can hold one of three types of data:
/// - A tag reference (tag name)
/// - A list of network IDs (can be a single ID)
/// - A list of inline elements (can be a single element, only supported by some HolderSets)
///
/// Use `readHolderSet` to easily read a HolderSet from NBT sent by a server.
/// Use `resolve_raw` to turn the HolderSet into a list of network IDs.
/// Use `resolve` to turn the HolderSet into a list of objects.
///
/// Note: `resolve_raw` will fail for inline HolderSets since inline elements don't have network IDs.
#[derive(Debug, Clone)]
pub struct GeyserHolderSet<T>
where
    T: Clone + Send + Sync,
{
    /// The registry this HolderSet belongs to
    registry: JavaRegistryKey<T>,
    /// Tag reference (if this is a tag HolderSet)
    tag: Option<Tag<T>>,
    /// List of network IDs (if this is an ID list HolderSet)
    holders: Option<Vec<i32>>,
    /// List of inline elements (if this is an inline HolderSet)
    inline: Option<Vec<T>>,
}

impl<T> GeyserHolderSet<T>
where
    T: Clone + Send + Sync,
{
    /// Private constructor for empty HolderSet
    fn new_empty(registry: JavaRegistryKey<T>) -> Self {
        Self {
            registry,
            tag: None,
            holders: Some(Vec::new()),
            inline: None,
        }
    }

    /// Constructor for ID list HolderSet
    pub fn new_holders(registry: JavaRegistryKey<T>, holders: Vec<i32>) -> Self {
        Self {
            registry,
            tag: None,
            holders: Some(holders),
            inline: None,
        }
    }

    /// Constructor for tag HolderSet
    pub fn new_tag(registry: JavaRegistryKey<T>, tag: Tag<T>) -> Self {
        Self {
            registry,
            tag: Some(tag),
            holders: None,
            inline: None,
        }
    }

    /// Constructor for inline HolderSet
    pub fn new_inline(registry: JavaRegistryKey<T>, inline: Vec<T>) -> Self {
        Self {
            registry,
            tag: None,
            holders: None,
            inline: Some(inline),
        }
    }

    /// Constructs an empty GeyserHolderSet
    pub fn empty(registry: JavaRegistryKey<T>) -> Self {
        Self::new_empty(registry)
    }

    /// Get the registry this HolderSet belongs to
    pub fn registry(&self) -> &JavaRegistryKey<T> {
        &self.registry
    }

    /// Get the tag reference (if this is a tag HolderSet)
    pub fn tag(&self) -> Option<&Tag<T>> {
        self.tag.as_ref()
    }

    /// Get the list of network IDs (if this is an ID list HolderSet)
    pub fn holders(&self) -> Option<&[i32]> {
        self.holders.as_deref()
    }

    /// Get the list of inline elements (if this is an inline HolderSet)
    pub fn inline(&self) -> Option<&[T]> {
        self.inline.as_deref()
    }

    /// Check if this HolderSet is empty
    pub fn is_empty(&self) -> bool {
        match (&self.tag, &self.holders, &self.inline) {
            (None, Some(holders), None) => holders.is_empty(),
            (None, None, None) => true,
            _ => false,
        }
    }

    /// Reads a HolderSet from NBT. Does not support reading HolderSets that can hold inline values.
    ///
    /// # Arguments
    /// * `registry` - The registry the HolderSet contains IDs from
    /// * `holder_set` - The HolderSet as NBT value (can be String, List, or Map)
    /// * `id_mapper` - Function that maps a Key to its network ID
    pub fn read_holder_set<F>(
        registry: JavaRegistryKey<T>,
        holder_set: Option<&NbtValue>,
        id_mapper: F,
    ) -> Self
    where
        F: Fn(&Identifier) -> i32,
    {
        Self::read_holder_set_with_reader(registry, holder_set, id_mapper, None::<fn(&std::collections::HashMap<String, NbtValue>) -> T>)
    }

    /// Reads a HolderSet from NBT with support for inline elements.
    ///
    /// # Arguments
    /// * `registry` - The registry the HolderSet contains IDs from
    /// * `holder_set` - The HolderSet as NBT value
    /// * `id_mapper` - Function that maps a Key to its network ID
    /// * `reader` - Optional function to read inline registry elements from NBT
    pub fn read_holder_set_with_reader<F, R>(
        registry: JavaRegistryKey<T>,
        holder_set: Option<&NbtValue>,
        id_mapper: F,
        reader: Option<R>,
    ) -> Self
    where
        F: Fn(&Identifier) -> i32,
        R: Fn(&std::collections::HashMap<String, NbtValue>) -> T,
    {
        let Some(value) = holder_set else {
            return Self::new_empty(registry);
        };

        match value {
            // Single inline element (as NBT map)
            NbtValue::Compound(map) if reader.is_some() => {
                let reader = reader.unwrap();
                Self::new_inline(registry, vec![reader(map)])
            }
            // String: either a tag (#tagname) or single element ID
            NbtValue::String(s) => {
                if s.starts_with('#') {
                    // Tag reference
                    let tag_name = &s[1..]; // Remove '#' prefix
                    let tag_id = Identifier::parse(tag_name).unwrap_or_else(|_| {
                        tracing::warn!("Invalid tag identifier: {}", tag_name);
                        Identifier::minecraft("invalid").unwrap()
                    });
                    Self::new_tag(registry.clone(), Tag::new(registry, tag_id))
                } else if s.is_empty() {
                    Self::new_empty(registry)
                } else {
                    // Single element ID
                    let key = Identifier::parse(s.as_str()).unwrap_or_else(|_| {
                        tracing::warn!("Invalid identifier: {}", s);
                        Identifier::minecraft("invalid").unwrap()
                    });
                    let id = id_mapper(&key);
                    Self::new_holders(registry, vec![id])
                }
            }
            // List: either list of IDs or list of inline elements
            NbtValue::List(list) => {
                if list.is_empty() {
                    return Self::new_empty(registry);
                }

                // Check first element to determine list type
                match &list[0] {
                    NbtValue::Compound(_) if reader.is_some() => {
                        // List of inline elements
                        let reader = reader.unwrap();
                        let elements: Vec<T> = list
                            .iter()
                            .filter_map(|v| {
                                if let NbtValue::Compound(map) = v {
                                    Some(reader(map))
                                } else {
                                    None
                                }
                            })
                            .collect();
                        Self::new_inline(registry, elements)
                    }
                    NbtValue::String(_) => {
                        // List of string IDs
                        let ids: Vec<i32> = list
                            .iter()
                            .filter_map(|v| {
                                if let NbtValue::String(s) = v {
                                    let key = Identifier::parse(s.as_str()).ok()?;
                                    Some(id_mapper(&key))
                                } else {
                                    None
                                }
                            })
                            .collect();
                        Self::new_holders(registry, ids)
                    }
                    _ => {
                        tracing::warn!(
                            "Unexpected NBT type in HolderSet list for registry {:?}",
                            registry.registry_key
                        );
                        Self::new_empty(registry)
                    }
                }
            }
            _ => {
                let expected = if reader.is_some() {
                    "either a tag, a string ID, an inline registry element, a list of string IDs, or a list of inline registry elements"
                } else {
                    "either a tag, a string ID, or a list of string IDs"
                };
                tracing::warn!(
                    "Failed parsing HolderSet for registry {:?}! Expected {}, found {:?}",
                    registry.registry_key,
                    expected,
                    value
                );
                Self::new_empty(registry)
            }
        }
    }
}

impl<T> GeyserHolderSet<T>
where
    T: Clone + Send + Sync,
{
    /// Resolves this holder set into its raw network IDs, using `tag_cache` to look up a tag
    /// reference's contents. `None` for inline holder sets, matching Java's
    /// `resolveRaw`/`IllegalStateException` for that case - inline elements aren't registered
    /// and have no network ID.
    ///
    /// Ported from: `GeyserHolderSet.resolveRaw(TagCache)`.
    pub fn resolve_raw(&self, tag_cache: &super::super::TagCache) -> Option<Vec<i32>> {
        if self.inline.is_some() {
            return None;
        }
        if let Some(holders) = &self.holders {
            return Some(holders.clone());
        }
        let tag = self.tag.as_ref().expect(
            "GeyserHolderSet must have a tag if it doesn't have a list of IDs or inline elements",
        );
        let registry_key = identifier_to_resource_key(&self.registry.registry_key);
        let tag_key = identifier_to_resource_key(&tag.tag);
        Some(tag_cache.get_raw(&registry_key, &tag_key))
    }

    /// Resolves this holder set into a list of objects. If this is a list of IDs, `by_id` maps
    /// each one back to an object (IDs with no match are silently dropped, matching Java's
    /// `TagCache.mapRawArray` skipping unresolvable IDs). If this is a tag, it's resolved via
    /// `tag_cache` first. If this is an inline holder set, the inline elements are returned
    /// directly.
    ///
    /// Ported from: `GeyserHolderSet.resolve(GeyserSession)`.
    pub fn resolve<F>(&self, tag_cache: &super::super::TagCache, by_id: F) -> Vec<T>
    where
        F: Fn(i32) -> Option<T>,
    {
        if let Some(inline) = &self.inline {
            return inline.clone();
        }
        self.resolve_raw(tag_cache)
            .unwrap_or_default()
            .into_iter()
            .filter_map(by_id)
            .collect()
    }

    /// Checks whether the given network ID is present in this holder set. Callers resolve the
    /// candidate object's own network ID themselves (this port has no generic, reliable
    /// object-to-network-ID conversion shared across every `T` this type is used for).
    ///
    /// Ported from: `GeyserHolderSet.contains(GeyserSession, Object)`/`TagCache.is(GeyserHolderSet, Object)`.
    /// Always `false` for inline holder sets, matching Java (inline elements have no network ID
    /// to compare against).
    pub fn contains_id(&self, tag_cache: &super::super::TagCache, network_id: i32) -> bool {
        if self.inline.is_some() {
            return false;
        }
        self.resolve_raw(tag_cache)
            .unwrap_or_default()
            .contains(&network_id)
    }
}

/// Converts a Java registry/tag `Identifier` to the `ResourceKey` shape `TagCache` is keyed by.
fn identifier_to_resource_key(identifier: &Identifier) -> geyserite_protocol_java::data::ResourceKey {
    geyserite_protocol_java::data::ResourceKey::new(identifier.namespace(), identifier.path())
}

impl<T> PartialEq for GeyserHolderSet<T>
where
    T: Clone + Send + Sync + PartialEq,
{
    fn eq(&self, other: &Self) -> bool {
        self.registry == other.registry
            && self.tag == other.tag
            && self.holders == other.holders
            && self.inline == other.inline
    }
}

impl<T> Eq for GeyserHolderSet<T> where T: Clone + Send + Sync + PartialEq + Eq {}

#[cfg(test)]
mod resolution_tests {
    use super::*;
    use crate::session::cache::registry::RegistryCacheLookup;
    use crate::session::cache::TagCache;
    use std::sync::Arc;

    fn string_registry() -> JavaRegistryKey<String> {
        JavaRegistryKey::new(
            Identifier::minecraft("test_registry").unwrap(),
            Arc::new(RegistryCacheLookup),
        )
    }

    #[test]
    fn holder_list_resolves_raw_ids_directly_without_tag_cache() {
        let registry = string_registry();
        let set = GeyserHolderSet::new_holders(registry, vec![1, 2, 3]);
        let tag_cache = TagCache::new();

        assert_eq!(set.resolve_raw(&tag_cache), Some(vec![1, 2, 3]));
        assert!(set.contains_id(&tag_cache, 2));
        assert!(!set.contains_id(&tag_cache, 4));
    }

    #[test]
    fn tag_resolves_through_tag_cache() {
        let registry = string_registry();
        let tag = Tag::new(registry.clone(), Identifier::minecraft("my_tag").unwrap());
        let set = GeyserHolderSet::new_tag(registry, tag);

        let tag_cache = TagCache::new();
        let mut tags = std::collections::HashMap::new();
        let mut registry_tags = std::collections::HashMap::new();
        registry_tags.insert(
            geyserite_protocol_java::data::ResourceKey::minecraft("my_tag"),
            vec![10, 20],
        );
        tags.insert(
            geyserite_protocol_java::data::ResourceKey::minecraft("test_registry"),
            registry_tags,
        );
        tag_cache.load_tags(tags);

        assert_eq!(set.resolve_raw(&tag_cache), Some(vec![10, 20]));
        assert!(set.contains_id(&tag_cache, 10));
        assert!(!set.contains_id(&tag_cache, 30));

        let objects = set.resolve(&tag_cache, |id| Some(format!("item-{id}")));
        assert_eq!(objects, vec!["item-10".to_string(), "item-20".to_string()]);
    }

    #[test]
    fn inline_holder_set_resolves_to_inline_elements_but_has_no_raw_ids() {
        let registry = string_registry();
        let set = GeyserHolderSet::new_inline(registry, vec!["a".to_string(), "b".to_string()]);
        let tag_cache = TagCache::new();

        assert_eq!(set.resolve_raw(&tag_cache), None);
        assert!(!set.contains_id(&tag_cache, 1));
        assert_eq!(
            set.resolve(&tag_cache, |_| None),
            vec!["a".to_string(), "b".to_string()]
        );
    }

    #[test]
    fn resolve_silently_drops_ids_with_no_match() {
        let registry = string_registry();
        let set = GeyserHolderSet::new_holders(registry, vec![1, 2, 3]);
        let tag_cache = TagCache::new();

        let objects = set.resolve(&tag_cache, |id| if id == 2 { Some("only-two".to_string()) } else { None });
        assert_eq!(objects, vec!["only-two".to_string()]);
    }
}
