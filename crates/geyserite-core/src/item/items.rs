//! Item registry
//!
//! Ported from: org/geysermc/geyser/item/Items.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/Items.java
//!
//! NOTE: This is a stub registry. Full item definitions can be generated
//! when proper registry infrastructure is in place.
//!
//! For now, this module provides the registry interface without the full item list.

use std::collections::HashMap;
use once_cell::sync::Lazy;

/// Global item registry
/// TODO: Populate with full item definitions when registry infrastructure is ready
pub static ITEMS: Lazy<HashMap<String, ItemDefinition>> = Lazy::new(|| {
    HashMap::new()
});

/// Item definition placeholder
/// TODO: Replace with proper Item type from types module
#[derive(Debug, Clone)]
pub struct ItemDefinition {
    pub identifier: String,
    pub java_id: Option<i32>,
}

impl ItemDefinition {
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            java_id: None,
        }
    }
}

/// Get an item by identifier
pub fn get_item(identifier: &str) -> Option<&ItemDefinition> {
    ITEMS.get(identifier)
}

/// Register an item (used during initialization)
pub fn register_item(item: ItemDefinition) {
    // TODO: Implement proper registration when we have mutable registry
}
