//! Inventory system
//!
//! Ported from: org/geysermc/geyser/inventory/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/inventory
//!
//! This module provides the inventory system for Geyserite, including:
//! - GeyserItemStack: Item wrapper with metadata
//! - Inventory: Base inventory storage
//! - PlayerInventory: Player's personal inventory
//! - Container: Block/entity containers
//! - Click/ClickPlan: Inventory action simulation
//! - InventoryHolder: Combines inventory with translator

pub mod click;
pub mod container;
pub mod holder;
pub mod inventory;
pub mod item_stack;
pub mod player_inventory;
pub mod slot;

// Re-exports for convenience
pub use click::{Click, ClickPlan, ContainerAction, ContainerActionType};
pub use container::{
    AnvilContainer, BeaconContainer, Container, EnchantingContainer, LecternContainer,
    MerchantContainer, MerchantTrade,
};
pub use holder::InventoryHolder;
pub use inventory::{ContainerType, Inventory};
pub use item_stack::{can_stack, Enchantment, GeyserItemStack, ItemComponents};
pub use player_inventory::PlayerInventory;
pub use slot::{
    BedrockContainerName, BedrockContainerSlot, ContainerSlotType, JavaSlotResult, SlotType,
    bedrock_to_java_container_slot, bedrock_to_java_player_slot,
};
