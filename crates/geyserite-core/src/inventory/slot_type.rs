//! Inventory slot types
//!
//! Ported from: org/geysermc/geyser/inventory/SlotType.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/inventory/SlotType.java

/// Inventory slot types
///
/// Ported from: org/geysermc/geyser/inventory/SlotType.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/inventory/SlotType.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SlotType {
    Normal,
    Output,
    FurnaceOutput,
}
