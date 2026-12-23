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
pub use chest::{DoubleChestInventoryTranslator, SingleChestInventoryTranslator};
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
pub use player::{update_crafting_grid, PlayerInventoryTranslator};
pub use shulker::ShulkerInventoryTranslator;
pub use smithing::SmithingInventoryTranslator;
pub use stonecutter::StonecutterInventoryTranslator;

/// Initialize the inventory translator registry with all translators
///
/// # Mount inventories (horse/donkey/llama/camel) are NOT registered here - by design
///
/// Java's own static registration table (`InventoryTranslator.java`'s `INVENTORY_TRANSLATORS`
/// map) has no `ContainerType.HORSE` entry - mount screens never arrive via
/// `ClientboundOpenScreenPacket`/this `ContainerType`-keyed registry at all. They arrive via a
/// dedicated `ClientboundMountScreenOpenPacket`, handled by
/// `translator/protocol/java/inventory/mount_screen_open.rs::JavaMountScreenOpenTranslator`,
/// which constructs the right `mount::MountInventoryTranslator`/`DonkeyInventoryTranslator`/
/// `LlamaInventoryTranslator` directly based on entity type and opens it without ever touching
/// this function. Do not add a `ContainerType::Horse` (or similar) variant/registration here to
/// "wire mounts in" - that would diverge from Java, which has no such registry entry.
pub fn init_registry() -> InventoryTranslatorRegistry {
    use std::sync::Arc;
    use crate::inventory::ContainerType;

    let mut registry = InventoryTranslatorRegistry::new();

    // Chest/barrel/ender-chest UIs. Matches Java's static registration table in
    // `InventoryTranslator.java`:
    //   put(GENERIC_9X1, new SingleChestInventoryTranslator(9));
    //   put(GENERIC_9X2, new SingleChestInventoryTranslator(18));
    //   put(GENERIC_9X3, new SingleChestInventoryTranslator(27));
    //   put(GENERIC_9X4, new DoubleChestInventoryTranslator(36));
    //   put(GENERIC_9X5, new DoubleChestInventoryTranslator(45));
    //   put(GENERIC_9X6, new DoubleChestInventoryTranslator(54));
    // This dispatch is purely a static, size-keyed table - not a runtime "is this actually a
    // double chest" check. `SingleChestInventoryTranslator`/`DoubleChestInventoryTranslator`
    // each independently attempt real-block reuse inside their own `prepare_inventory` (see
    // `chest/single_chest_inventory_translator.rs`'s `can_use_real_block` and
    // `chest/double_chest_inventory_translator.rs`'s `can_use_real_block`), falling back to a
    // spawned fake block only when no valid real block is available - unlike the previous
    // `BlockInventoryTranslator` registration here, which always spawned a fake block.
    registry.register(
        ContainerType::Generic9x1,
        Arc::new(SingleChestInventoryTranslator::new(9)),
    );
    registry.register(
        ContainerType::Generic9x2,
        Arc::new(SingleChestInventoryTranslator::new(18)),
    );
    registry.register(
        ContainerType::Generic9x3,
        Arc::new(SingleChestInventoryTranslator::new(27)),
    );
    registry.register(
        ContainerType::Generic9x4,
        Arc::new(DoubleChestInventoryTranslator::new(36)),
    );
    registry.register(
        ContainerType::Generic9x5,
        Arc::new(DoubleChestInventoryTranslator::new(45)),
    );
    registry.register(
        ContainerType::Generic9x6,
        Arc::new(DoubleChestInventoryTranslator::new(54)),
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

#[cfg(test)]
mod registry_wiring_tests {
    //! Regression tests for the chest/barrel/ender-chest registry-wiring fix.
    //!
    //! Before this fix, `init_registry()` routed `ContainerType::Generic9x1`..`Generic9x6`
    //! (chests, barrels, ender chests) to the generic `BlockInventoryTranslator`, which always
    //! spawns a fake/virtual holder block and never attempts real-block reuse - even though
    //! `SingleChestInventoryTranslator`/`DoubleChestInventoryTranslator` had fully-ported,
    //! unit-tested real-block-reuse logic sitting unused. These tests exercise the actual
    //! `init_registry()` -> `InventoryTranslatorRegistry::get()` dispatch path (not the chest
    //! translators' own unit tests, which construct the structs directly and never touch the
    //! registry), and assert on a behavior that provably distinguishes the real chest
    //! translators from `BlockInventoryTranslator`: `java_slot_to_bedrock_container` returns
    //! `ContainerSlotType::LEVEL_ENTITY`/`BARREL` for in-container slots on the chest
    //! translators (ported from `ChestInventoryTranslator#javaSlotToBedrockContainer`), whereas
    //! `BlockInventoryTranslator` (via its `BaseInventoryTranslator` delegate) returns the
    //! generic `ContainerSlotType::CONTAINER` instead. `Arc<dyn InventoryTranslator>` can't be
    //! downcast to a concrete type without extra `Any` plumbing, so this behavioral difference -
    //! rather than a type check - is what actually proves the registry reaches the real chest
    //! translator, not just that *some* translator with the right `size()` got registered.

    use super::*;
    use crate::inventory::{ContainerSlotType, ContainerType, Inventory};

    fn container_slot_type_at(container_type: ContainerType, java_slot: i32) -> ContainerSlotType {
        let registry = init_registry();
        let translator = registry.get(Some(container_type));
        let inventory = Inventory::new(1, translator.size(), Some(container_type));
        translator
            .java_slot_to_bedrock_container(java_slot, &inventory)
            .container
    }

    #[test]
    fn generic9x1_dispatches_to_single_chest_translator_not_block_inventory_translator() {
        assert_eq!(
            container_slot_type_at(ContainerType::Generic9x1, 0),
            ContainerSlotType::LevelEntity
        );
    }

    #[test]
    fn generic9x2_dispatches_to_single_chest_translator_not_block_inventory_translator() {
        assert_eq!(
            container_slot_type_at(ContainerType::Generic9x2, 0),
            ContainerSlotType::LevelEntity
        );
    }

    #[test]
    fn generic9x3_chest_or_ender_chest_dispatches_to_single_chest_translator() {
        // GENERIC_9X3 is what chests, ender chests, and (non-barrel) barrels all resolve to.
        assert_eq!(
            container_slot_type_at(ContainerType::Generic9x3, 0),
            ContainerSlotType::LevelEntity
        );
    }

    #[test]
    fn generic9x3_barrel_reports_barrel_slot_type_not_level_entity() {
        // A real barrel reused via `SingleChestInventoryTranslator::can_use_real_block` sets
        // `Inventory::is_barrel`, which should flip the reported Bedrock container slot type
        // from LEVEL_ENTITY to BARREL - the one place a barrel differs from a plain chest.
        let registry = init_registry();
        let translator = registry.get(Some(ContainerType::Generic9x3));
        let mut inventory = Inventory::new(1, translator.size(), Some(ContainerType::Generic9x3));
        inventory.set_is_barrel(true);

        assert_eq!(
            translator.java_slot_to_bedrock_container(0, &inventory).container,
            ContainerSlotType::Barrel
        );
    }

    #[test]
    fn generic9x4_dispatches_to_double_chest_translator_not_block_inventory_translator() {
        assert_eq!(
            container_slot_type_at(ContainerType::Generic9x4, 0),
            ContainerSlotType::LevelEntity
        );
    }

    #[test]
    fn generic9x5_dispatches_to_double_chest_translator_not_block_inventory_translator() {
        assert_eq!(
            container_slot_type_at(ContainerType::Generic9x5, 0),
            ContainerSlotType::LevelEntity
        );
    }

    #[test]
    fn generic9x6_double_chest_dispatches_to_double_chest_translator() {
        assert_eq!(
            container_slot_type_at(ContainerType::Generic9x6, 0),
            ContainerSlotType::LevelEntity
        );
    }

    #[test]
    fn chest_container_types_report_the_sizes_java_registers_them_with() {
        // Matches Java's `InventoryTranslator.java` static registration table exactly:
        //   GENERIC_9X1 -> SingleChestInventoryTranslator(9)
        //   GENERIC_9X2 -> SingleChestInventoryTranslator(18)
        //   GENERIC_9X3 -> SingleChestInventoryTranslator(27)
        //   GENERIC_9X4 -> DoubleChestInventoryTranslator(36)
        //   GENERIC_9X5 -> DoubleChestInventoryTranslator(45)
        //   GENERIC_9X6 -> DoubleChestInventoryTranslator(54)
        let registry = init_registry();
        let cases = [
            (ContainerType::Generic9x1, 9),
            (ContainerType::Generic9x2, 18),
            (ContainerType::Generic9x3, 27),
            (ContainerType::Generic9x4, 36),
            (ContainerType::Generic9x5, 45),
            (ContainerType::Generic9x6, 54),
        ];
        for (container_type, expected_size) in cases {
            let translator = registry.get(Some(container_type));
            assert_eq!(
                translator.size(),
                expected_size,
                "unexpected size for {container_type:?}"
            );
        }
    }
}
