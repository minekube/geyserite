//! Stonecutter recipe data
//!
//! Ported from: org/geysermc/geyser/inventory/recipe/GeyserStonecutterData.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/inventory/recipe/GeyserStonecutterData.java

use geyserite_protocol_java::packets::clientbound::ItemStackJava;

/// Stonecutter recipe data
///
/// Ported from: org/geysermc/geyser/inventory/recipe/GeyserStonecutterData.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/inventory/recipe/GeyserStonecutterData.java
#[derive(Debug, Clone)]
pub struct GeyserStonecutterData {
    /// The button that needs to be pressed for Java Edition to accept this item
    pub button_id: i32,
    /// The expected output of this item when cut
    pub output: Option<ItemStackJava>,
}

impl GeyserStonecutterData {
    pub fn new(button_id: i32, output: Option<ItemStackJava>) -> Self {
        Self { button_id, output }
    }
}
