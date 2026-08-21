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
pub use click::{
    Click, ClickAction, ClickPlan, ContainerAction, ContainerActionType,
    get_click_for_hotbar_swap,
};
pub use container::{
    AnvilContainer, BeaconContainer, CartographyContainer, Container, EnchantingContainer,
    Generic9X3Container, LecternContainer, MerchantContainer, MerchantTrade,
};
pub use holder::InventoryHolder;
pub use inventory::{ContainerType, Inventory};
pub use item_stack::{can_stack, Enchantment, GeyserItemStack, ItemComponents};
pub use player_inventory::PlayerInventory;
pub use potion::Potion;
pub use recipe::{
    FurnaceRecipeType, GeyserRecipe, GeyserShapedRecipe, GeyserShapelessRecipe,
    GeyserSmithingRecipe, GeyserStonecutterData, ItemStackData, RecipeCache, RecipeData,
    SlotDisplay,
};
pub use slot::{
    BedrockContainerName, BedrockContainerSlot, ContainerSlotType, JavaSlotResult, SlotType,
    bedrock_to_java_container_slot, bedrock_to_java_player_slot,
};
pub use enchantment::BedrockEnchantment;
pub use banner::{
    BannerPattern, DyeColor, get_loom_button_index, NO_ITEM_REQUIRED_PATTERNS,
    convert_banner_pattern, convert_banner_patterns_from_nbt,
    is_ominous_banner, is_ominous_banner_nbt,
};
pub use instrument::{BedrockInstrument, GeyserInstrument};
pub use updater::{DefaultInventoryUpdater, InventoryUpdater, UIInventoryUpdater, UI_INVENTORY_UPDATER};
pub use item::StoredItemMappings;
