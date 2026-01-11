//! Boat item
//!
//! Ported from: org/geysermc/geyser/item/type/BoatItem.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/type/BoatItem.java

use super::super::Item;

/// Boat item
///
/// Ported from: org/geysermc/geyser/item/type/BoatItem.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/type/BoatItem.java
pub struct BoatItem {
    item: Item,
}

impl BoatItem {
    pub fn new(java_identifier: String, bedrock_identifier: String, java_id: i32) -> Self {
        Self {
            item: Item::new(java_identifier, bedrock_identifier, java_id),
        }
    }

    pub fn item(&self) -> &Item {
        &self.item
    }
}
