//! Item data
//!
//! Ported from: org/geysermc/geyser/util/ItemData.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/ItemData.java

/// Item data for network transmission
///
/// Ported from: org/geysermc/geyser/util/ItemData.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/ItemData.java
#[derive(Debug, Clone)]
pub struct ItemData {
    pub id: i32,
    pub damage: i32,
    pub count: i32,
    pub tag: Option<nbtx::Value>,
}

impl ItemData {
    pub fn new(id: i32, damage: i32, count: i32, tag: Option<nbtx::Value>) -> Self {
        Self {
            id,
            damage,
            count,
            tag,
        }
    }
}
