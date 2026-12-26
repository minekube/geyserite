//! Inventory system
//!
//! Ported from: org/geysermc/geyser/inventory/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/inventory
//!
//! This module provides the inventory system for Geyserite, including:
//! - GeyserItemStack: Item wrapper with metadata
//! - Inventory: Base inventory storage
//! - PlayerInventory: Player's personal inventory
//! - Click/ClickPlan: Inventory action simulation
//! - InventoryHolder: Combines inventory with translator

pub mod banner;
pub mod click;
pub mod enchantment;
pub mod holder;
pub mod instrument;
#[expect(clippy::module_inception, reason = "the class of Java has the same name as its package")]
pub mod inventory;
pub mod item_stack;
pub mod player_inventory;
pub mod potion;
pub mod recipe;
pub mod recipe_cache;
pub mod recipe_util;
pub mod slot;
mod stored_components;
pub mod trim_recipe;
pub mod updater;

// Re-exports for convenience
pub use banner::{
    convert_banner_patterns_from_nbt, get_loom_button_index,
    is_ominous_banner, is_ominous_banner_nbt, BannerPattern, DyeColor, NO_ITEM_REQUIRED_PATTERNS,
};
pub use click::{Click, ClickPlan};
pub use enchantment::BedrockEnchantment;
pub use holder::{InventoryHolder, InventoryHolderRef};
pub use instrument::{BedrockInstrument, GeyserInstrument};
pub use geyserite_protocol_java::packets::ContainerType;
pub use inventory::{EnchantOptionField, EnchantOptionState, Inventory, MerchantState};
pub use item_stack::{can_stack, GeyserItemStack};
pub use player_inventory::PlayerInventory;
pub use potion::Potion;
pub use recipe::{
    FurnaceRecipeType, GeyserShapedRecipe, GeyserShapelessRecipe,
    GeyserSmithingRecipe, GeyserStonecutterData, RecipeData,
    SlotDisplay,
};
pub use recipe_cache::RecipeCache;
pub use slot::{BedrockContainerSlot, ContainerSlotType, SlotType};
