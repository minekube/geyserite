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

pub mod anvil;
pub mod base;
pub mod beacon;
pub mod brewing;
pub mod bundle;
pub mod cartography;
pub mod chest;
pub mod crafter;
pub mod crafting;
pub mod enchanting;
pub mod furnace;
pub mod generic3x3;
pub mod grindstone;
pub mod hopper;
pub mod horse;
pub mod lectern;
pub mod loom;
pub mod merchant;
pub mod mount;
pub mod player;
pub mod shulker;
pub mod smithing;
pub mod stonecutter;

// Re-exports
pub use anvil::AnvilInventoryTranslator;
pub use base::{
    BaseInventoryTranslator, BlockInventoryTranslator, InventoryTranslator,
    InventoryTranslatorRegistry, ItemStackRequestSlotData, PLAYER_INVENTORY_OFFSET,
    PLAYER_INVENTORY_SIZE,
};
pub use beacon::BeaconInventoryTranslator;
pub use brewing::BrewingInventoryTranslator;
pub use bundle::{handle_bundle_request, is_bundle_item, is_bundle_slot};
pub use cartography::CartographyInventoryTranslator;
pub use crafter::CrafterInventoryTranslator;
pub use crafting::CraftingInventoryTranslator;
pub use enchanting::EnchantingInventoryTranslator;
pub use furnace::FurnaceInventoryTranslator;
pub use generic3x3::Generic3x3InventoryTranslator;
pub use grindstone::GrindstoneInventoryTranslator;
pub use hopper::HopperInventoryTranslator;
pub use lectern::LecternInventoryTranslator;
pub use loom::LoomInventoryTranslator;
pub use merchant::MerchantInventoryTranslator;
pub use mount::{
    ChestedHorseInventoryTranslator, DonkeyInventoryTranslator, LlamaInventoryTranslator,
    MountInventoryTranslator,
};
pub use player::PlayerInventoryTranslator;
pub use shulker::ShulkerInventoryTranslator;
pub use smithing::SmithingInventoryTranslator;
pub use stonecutter::StonecutterInventoryTranslator;

/// Initialize the inventory translator registry with all translators
pub fn init_registry() -> InventoryTranslatorRegistry {
    use std::sync::Arc;
    use crate::inventory::ContainerType;

    let mut registry = InventoryTranslatorRegistry::new();

    // Chest translators (use generic BlockInventoryTranslator)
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

    // Furnace translators (specialized for furnace slot types)
    registry.register(
        ContainerType::Furnace,
        Arc::new(FurnaceInventoryTranslator::new()),
    );
    registry.register(
        ContainerType::BlastFurnace,
        Arc::new(FurnaceInventoryTranslator::blast_furnace()),
    );
    registry.register(
        ContainerType::Smoker,
        Arc::new(FurnaceInventoryTranslator::smoker()),
    );

    // Crafting table (specialized with 3x3 grid)
    registry.register(
        ContainerType::Crafting,
        Arc::new(CraftingInventoryTranslator::new()),
    );

    // Hopper (specialized for LEVEL_ENTITY slot type)
    registry.register(
        ContainerType::Hopper,
        Arc::new(HopperInventoryTranslator::new()),
    );

    // Specialized inventory translators
    registry.register(
        ContainerType::Anvil,
        Arc::new(AnvilInventoryTranslator::new()),
    );
    registry.register(
        ContainerType::Beacon,
        Arc::new(BeaconInventoryTranslator::new()),
    );
    registry.register(
        ContainerType::BrewingStand,
        Arc::new(BrewingInventoryTranslator::new()),
    );
    registry.register(
        ContainerType::Enchantment,
        Arc::new(EnchantingInventoryTranslator::new()),
    );
    // Shulker box uses specialized translator for proper slot types
    registry.register(
        ContainerType::ShulkerBox,
        Arc::new(ShulkerInventoryTranslator::new()),
    );
    registry.register(
        ContainerType::Grindstone,
        Arc::new(GrindstoneInventoryTranslator::new()),
    );
    registry.register(
        ContainerType::Loom,
        Arc::new(LoomInventoryTranslator::new()),
    );
    registry.register(
        ContainerType::Stonecutter,
        Arc::new(StonecutterInventoryTranslator::new()),
    );
    registry.register(
        ContainerType::Cartography,
        Arc::new(CartographyInventoryTranslator::new()),
    );
    registry.register(
        ContainerType::Smithing,
        Arc::new(SmithingInventoryTranslator::new()),
    );
    registry.register(
        ContainerType::Generic3x3,
        Arc::new(Generic3x3InventoryTranslator::new()),
    );
    registry.register(
        ContainerType::Crafter3x3,
        Arc::new(CrafterInventoryTranslator::new()),
    );
    registry.register(
        ContainerType::Merchant,
        Arc::new(MerchantInventoryTranslator::new()),
    );
    registry.register(
        ContainerType::Lectern,
        Arc::new(LecternInventoryTranslator::new()),
    );

    registry
}
