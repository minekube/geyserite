//! Spawn egg item
//!
//! Ported from: org/geysermc/geyser/item/type/SpawnEggItem.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/type/SpawnEggItem.java

use super::super::Item;

/// Spawn egg item
///
/// Ported from: org/geysermc/geyser/item/type/SpawnEggItem.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/type/SpawnEggItem.java
pub struct SpawnEggItem {
    item: Item,
}

impl SpawnEggItem {
    pub fn new(java_identifier: String, bedrock_identifier: String, java_id: i32) -> Self {
        Self {
            item: Item::new(java_identifier, bedrock_identifier, java_id),
        }
    }

    pub fn item(&self) -> &Item {
        &self.item
    }
}
