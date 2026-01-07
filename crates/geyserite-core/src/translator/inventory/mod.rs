//! Inventory translators - handle container and item translations
//!
//! Ported from: org/geysermc/geyser/translator/inventory/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/translator/inventory
//!
//! This module contains translators for various inventory types:
//! - PlayerInventoryTranslator: Player's personal inventory
//! - ChestInventoryTranslators: Single and double chests
//! - FurnaceInventoryTranslators: Furnace, blast furnace, smoker
//! - CraftingInventoryTranslator: Crafting table
//! - And many more specialized containers

pub mod base;
pub mod bundle;

// Re-exports
pub use base::{
    BaseInventoryTranslator, BlockInventoryTranslator, InventoryTranslator,
    InventoryTranslatorRegistry, ItemStackRequestSlotData, PLAYER_INVENTORY_OFFSET,
    PLAYER_INVENTORY_SIZE,
};
pub use bundle::{handle_bundle_request, is_bundle_item, is_bundle_slot};

// TODO: Port individual inventory translators
// pub mod chest;
// pub mod furnace;
// pub mod crafting;
// pub mod anvil;
// pub mod beacon;
// pub mod brewing;
// pub mod enchanting;
// pub mod merchant;
// pub mod player;

/// Initialize the inventory translator registry with all translators
pub fn init_registry() -> InventoryTranslatorRegistry {
    use std::sync::Arc;
    use crate::inventory::ContainerType;

    let mut registry = InventoryTranslatorRegistry::new();

    // Chest translators
    registry.register(
        ContainerType::Generic9x1,
        Arc::new(BlockInventoryTranslator::new(9, 0, 0)),
    );
    registry.register(
        ContainerType::Generic9x2,
        Arc::new(BlockInventoryTranslator::new(18, 0, 0)),
    );
    registry.register(
        ContainerType::Generic9x3,
        Arc::new(BlockInventoryTranslator::new(27, 0, 0)),
    );
    registry.register(
        ContainerType::Generic9x4,
        Arc::new(BlockInventoryTranslator::new(36, 0, 0)),
    );
    registry.register(
        ContainerType::Generic9x5,
        Arc::new(BlockInventoryTranslator::new(45, 0, 0)),
    );
    registry.register(
        ContainerType::Generic9x6,
        Arc::new(BlockInventoryTranslator::new(54, 0, 0)),
    );

    // Furnace translators
    registry.register(
        ContainerType::Furnace,
        Arc::new(BlockInventoryTranslator::new(3, 0, 2)),
    );
    registry.register(
        ContainerType::BlastFurnace,
        Arc::new(BlockInventoryTranslator::new(3, 0, 2)),
    );
    registry.register(
        ContainerType::Smoker,
        Arc::new(BlockInventoryTranslator::new(3, 0, 2)),
    );

    // Other containers
    registry.register(
        ContainerType::Anvil,
        Arc::new(BlockInventoryTranslator::new(3, 0, 5)),
    );
    registry.register(
        ContainerType::Beacon,
        Arc::new(BlockInventoryTranslator::new(1, 0, 13)),
    );
    registry.register(
        ContainerType::BrewingStand,
        Arc::new(BlockInventoryTranslator::new(5, 0, 10)),
    );
    registry.register(
        ContainerType::Crafting,
        Arc::new(BlockInventoryTranslator::new(10, 0, 1)),
    );
    registry.register(
        ContainerType::Enchantment,
        Arc::new(BlockInventoryTranslator::new(2, 0, 12)),
    );
    registry.register(
        ContainerType::Hopper,
        Arc::new(BlockInventoryTranslator::new(5, 0, 8)),
    );
    registry.register(
        ContainerType::ShulkerBox,
        Arc::new(BlockInventoryTranslator::new(27, 0, 0)),
    );
    registry.register(
        ContainerType::Grindstone,
        Arc::new(BlockInventoryTranslator::new(3, 0, 26)),
    );
    registry.register(
        ContainerType::Loom,
        Arc::new(BlockInventoryTranslator::new(4, 0, 9)),
    );
    registry.register(
        ContainerType::Stonecutter,
        Arc::new(BlockInventoryTranslator::new(2, 0, 20)),
    );
    registry.register(
        ContainerType::Cartography,
        Arc::new(BlockInventoryTranslator::new(3, 0, 22)),
    );
    registry.register(
        ContainerType::Smithing,
        Arc::new(BlockInventoryTranslator::new(4, 0, 21)),
    );

    registry
}
