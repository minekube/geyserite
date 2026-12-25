//! The items that mods add to the Java server
//!
//! Ported from: org/geysermc/geyser/registry/type/NonVanillaItemRegistration.java

use std::collections::{BTreeMap, HashMap};
use std::sync::LazyLock;

use geyserite_protocol_java::data::DataComponents;
use parking_lot::RwLock;

use crate::item::ResolvableComponent;

/// What is known about an item, no matter which Bedrock version it is shown on
#[derive(Debug)]
pub struct NonVanillaItem {
    pub identifier: String,
    pub java_id: i32,
    /// The components it has by default
    pub components: DataComponents,
    /// Those that depend on the registries of the server
    pub resolvable_components: Vec<ResolvableComponent>,
}

/// They stay until the process ends, like the ones of vanilla
#[derive(Default)]
struct Items {
    by_id: BTreeMap<i32, &'static NonVanillaItem>,
    by_identifier: HashMap<String, &'static NonVanillaItem>,
}

static ITEMS: LazyLock<RwLock<Items>> = LazyLock::new(RwLock::default);

impl NonVanillaItem {
    /// Does nothing if an item with the ID is already known, which happens once for each Bedrock
    /// version
    ///
    /// Ported from: `Items.register`
    pub fn register(self) {
        let mut items = ITEMS.write();
        if !items.by_id.contains_key(&self.java_id) {
            let item: &'static Self = Box::leak(Box::new(self));
            items.by_id.insert(item.java_id, item);
            items.by_identifier.insert(item.identifier.clone(), item);
        }
    }

    pub fn by_id(java_id: i32) -> Option<&'static Self> {
        ITEMS.read().by_id.get(&java_id).copied()
    }

    pub fn by_identifier(identifier: &str) -> Option<&'static Self> {
        ITEMS.read().by_identifier.get(identifier).copied()
    }

    /// In the order of their IDs
    pub fn all() -> Vec<&'static Self> {
        ITEMS.read().by_id.values().copied().collect()
    }
}
