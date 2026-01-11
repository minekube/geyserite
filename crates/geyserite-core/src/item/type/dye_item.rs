//! Dye item
//!
//! Ported from: org/geysermc/geyser/item/type/DyeItem.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/type/DyeItem.java

use super::super::Item;

/// Dye item
///
/// Ported from: org/geysermc/geyser/item/type/DyeItem.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/type/DyeItem.java
pub struct DyeItem {
    item: Item,
    dye_color: i32,
}

impl DyeItem {
    pub fn new(java_identifier: String, bedrock_identifier: String, java_id: i32, dye_color: i32) -> Self {
        Self {
            item: Item::new(java_identifier, bedrock_identifier, java_id),
            dye_color,
        }
    }

    pub fn item(&self) -> &Item {
        &self.item
    }

    pub fn dye_color(&self) -> i32 {
        self.dye_color
    }
}
