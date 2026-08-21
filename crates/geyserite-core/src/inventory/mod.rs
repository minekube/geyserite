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

pub mod banner;
pub mod click;
pub mod container;
pub mod enchantment;
pub mod holder;
pub mod instrument;
pub mod inventory;
pub mod item;
pub mod item_stack;
pub mod player_inventory;
pub mod potion;
pub mod recipe;
pub mod recipe_util;
pub mod slot;
pub mod trim_recipe;
pub mod updater;

// Re-exports for convenience
pub use banner::{
    convert_banner_pattern, convert_banner_patterns_from_nbt, get_loom_button_index,
    is_ominous_banner, is_ominous_banner_nbt, BannerPattern, DyeColor, NO_ITEM_REQUIRED_PATTERNS,
};
pub use click::{
    get_click_for_hotbar_swap, Click, ClickAction, ClickPlan, ContainerAction, ContainerActionType,
};
pub use container::{
    AnvilContainer, BeaconContainer, CartographyContainer, Container, EnchantingContainer,
    Generic9X3Container, LecternContainer, MerchantContainer, MerchantTrade,
};
pub use enchantment::BedrockEnchantment;
pub use holder::InventoryHolder;
pub use instrument::{BedrockInstrument, GeyserInstrument};
pub use inventory::{ContainerType, EnchantOptionField, EnchantOptionState, Inventory};
pub use item::StoredItemMappings;
pub use item_stack::{can_stack, Enchantment, GeyserItemStack, ItemComponents};
pub use player_inventory::PlayerInventory;
pub use potion::Potion;
pub use recipe::{
    FurnaceRecipeType, GeyserRecipe, GeyserShapedRecipe, GeyserShapelessRecipe,
    GeyserSmithingRecipe, GeyserStonecutterData, ItemStackData, RecipeCache, RecipeData,
    SlotDisplay,
};
pub use slot::{
    bedrock_to_java_container_slot, bedrock_to_java_player_slot, BedrockContainerName,
    BedrockContainerSlot, ContainerSlotType, JavaSlotResult, SlotType,
};
pub use updater::{
    DefaultInventoryUpdater, InventoryUpdater, UIInventoryUpdater, UI_INVENTORY_UPDATER,
};
