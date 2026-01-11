//! Item container slot data for hashing
//!
//! Ported from: org/geysermc/geyser/item/hashing/data/ItemContainerSlot.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/hashing/data/ItemContainerSlot.java

use geyserite_protocol_java::packets::clientbound::ItemStackJava;

/// Represents an item in a container slot
///
/// Ported from: org/geysermc/geyser/item/hashing/data/ItemContainerSlot.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/hashing/data/ItemContainerSlot.java
#[derive(Debug, Clone)]
pub struct ItemContainerSlot {
    pub index: usize,
    pub item: ItemStackJava,
}

impl ItemContainerSlot {
    pub fn new(index: usize, item: ItemStackJava) -> Self {
        Self { index, item }
    }
}
