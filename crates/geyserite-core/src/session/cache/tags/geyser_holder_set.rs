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
