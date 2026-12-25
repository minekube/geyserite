//! How the inventories of Java look to Bedrock
//!
//! Ported from: org/geysermc/geyser/translator/inventory/InventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/translator/inventory
//!
//! `base.rs` has what all of them share, `block.rs` the ones that belong to a block, and
//! `request.rs` what happens when the player moves items.

use std::sync::Arc;

use crate::inventory::ContainerType;

pub mod anvil;
pub mod base;
pub mod beacon;
pub mod block;
pub mod brewing;
pub mod bundle;
pub mod cartography;
pub mod chest;
pub mod crafter;
pub mod crafting;
pub mod creative;
pub mod enchanting;
pub mod furnace;
pub mod generic3x3;
pub mod grindstone;
pub mod hopper;
pub mod lectern;
pub mod loom;
pub mod merchant;
pub mod mount;
pub mod old_smithing;
pub mod player;
pub mod request;
pub mod shulker;
pub mod smithing;
pub mod stonecutter;

pub use base::{
    InventoryTranslator, InventoryTranslatorRegistry, Outcome, Placement, SlotTranslator,
    WindowSlot, PLAYER_INVENTORY_OFFSET, PLAYER_INVENTORY_SIZE,
};
pub use creative::{plan_creative_item, plan_creative_request, CreativePlan, CreativeRequest};
pub use player::{update_crafting_grid, PlayerInventoryTranslator};
pub use request::{
    plan_auto_crafting, plan_crafting, plan_request, PlanResult, Rejected, RequestInfo,
    RequestPlan, WindowView,
};

/// The translators by the type of container. Mounts aren't part of it, see `mount.rs`.
pub fn init_registry() -> InventoryTranslatorRegistry {
    let mut registry = InventoryTranslatorRegistry::new();
    let mut register = |container_type, translator: Arc<dyn InventoryTranslator>| {
        registry.register(container_type, translator);
    };

    register(ContainerType::Generic9x1, Arc::new(chest::single(1)));
    register(ContainerType::Generic9x2, Arc::new(chest::single(2)));
    register(ContainerType::Generic9x3, Arc::new(chest::single(3)));
    register(ContainerType::Generic9x4, Arc::new(chest::double(4)));
    register(ContainerType::Generic9x5, Arc::new(chest::double(5)));
    register(ContainerType::Generic9x6, Arc::new(chest::double(6)));

    register(ContainerType::Anvil, Arc::new(anvil::translator()));
    register(ContainerType::Beacon, Arc::new(beacon::translator()));
    register(ContainerType::BrewingStand, Arc::new(brewing::translator()));
    register(ContainerType::Cartography, Arc::new(cartography::translator()));
    register(ContainerType::Crafter3x3, Arc::new(crafter::translator()));
    register(ContainerType::Crafting, Arc::new(crafting::translator()));
    register(ContainerType::Enchantment, Arc::new(enchanting::translator()));
    register(ContainerType::Generic3x3, Arc::new(generic3x3::translator()));
    register(ContainerType::Grindstone, Arc::new(grindstone::translator()));
    register(ContainerType::Hopper, Arc::new(hopper::translator()));
    register(ContainerType::Lectern, Arc::new(lectern::translator()));
    register(ContainerType::Loom, Arc::new(loom::translator()));
    register(ContainerType::Merchant, Arc::new(merchant::translator()));
    register(ContainerType::ShulkerBox, Arc::new(shulker::translator()));
    register(ContainerType::Smithing, Arc::new(smithing::translator()));
    register(ContainerType::Stonecutter, Arc::new(stonecutter::translator()));

    register(ContainerType::BlastFurnace, Arc::new(furnace::blast_furnace()));
    register(ContainerType::Furnace, Arc::new(furnace::furnace()));
    register(ContainerType::Smoker, Arc::new(furnace::smoker()));

    registry
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::block::BlockState;

    fn translators() -> impl Iterator<Item = (ContainerType, Arc<dyn InventoryTranslator>)> {
        let registry = init_registry();
        // Geyser has no translator for the jukebox, whose window is closed again
        ContainerType::VALUES.iter().filter(|kind| **kind != ContainerType::Jukebox).map(move |&kind| {
            (kind, registry.get(kind).expect("every type has a translator"))
        })
    }

    #[test]
    fn the_ids_of_java_open_the_blocks_they_are_for() {
        let registry = init_registry();
        let block = |id| {
            let translator = registry.get(ContainerType::from_id(id).unwrap())?;
            Some(translator.block_holder()?.default_state().to_string())
        };
        let name = |id| block(id).map(|state| state.split('[').next().unwrap().to_string());
        // As the menus are registered in Java 26.4
        assert_eq!(name(8), None, "jukebox");
        assert_eq!(name(9).as_deref(), Some("minecraft:anvil"));
        assert_eq!(name(14).as_deref(), Some("minecraft:enchanting_table"));
        assert_eq!(name(15).as_deref(), Some("minecraft:furnace"));
        assert_eq!(name(22).as_deref(), Some("minecraft:smithing_table"));
        assert_eq!(name(25).as_deref(), Some("minecraft:stonecutter"));
        assert_eq!(ContainerType::from_id(26), None);
    }

    #[test]
    fn every_window_leads_to_the_slots_it_was_made_from() {
        for (container_type, translator) in translators() {
            let slots: std::collections::HashSet<_> =
                (0..translator.window_size()).filter_map(|slot| translator.window_slot(slot)).map(|slot| format!("{slot:?}")).collect();
            assert_eq!(slots.len() as i32, translator.window_size(), "{container_type:?}");
            assert_eq!(translator.window_slot(translator.window_size()), None);
        }
    }

    #[test]
    fn a_requested_slot_is_the_one_that_was_shown() {
        for (container_type, translator) in translators() {
            for slot in 0..translator.window_size() {
                let shown = translator.java_slot_to_bedrock_container(slot);
                // Bedrock doesn't ask for the slot of the crafter's result
                if translator.window_slot(slot) == Some(WindowSlot::Own(9)) && slot == 45 {
                    continue;
                }
                let requested = translator.bedrock_slot_to_java(shown.container, shown.slot);
                assert_eq!(requested, slot, "{container_type:?}: {shown:?}");
            }
        }
    }

    #[test]
    fn fake_blocks_exist() {
        for (container_type, translator) in translators() {
            if let Some(block) = translator.block_holder() {
                let state = block.default_state().to_string();
                assert!(BlockState::by_identifier(&state).is_some(), "{container_type:?}: {state}");
            }
        }
        assert!(BlockState::by_identifier("minecraft:nether_portal[axis=x]").is_some());
    }
}
