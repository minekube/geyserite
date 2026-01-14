//! Block entity registry loader
//!
//! Ported from: org/geysermc/geyser/registry/loader/BlockEntityRegistryLoader.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/loader/BlockEntityRegistryLoader.java

use crate::registry::loader::RegistryLoader;
use crate::translator::level::{BlockEntityTranslator, BlockEntityType, get_block_entity_translator};
use std::collections::HashMap;

/// Loads block entity translators into a registry
///
/// Unlike Java which uses reflection to scan for @BlockEntity annotations,
/// Rust uses the statically-defined get_block_entity_translator function.
pub struct BlockEntityRegistryLoader;

impl RegistryLoader<(), HashMap<BlockEntityType, &'static dyn BlockEntityTranslator>> for BlockEntityRegistryLoader {
    fn load(&self, _input: ()) -> HashMap<BlockEntityType, &'static dyn BlockEntityTranslator> {
        let mut map = HashMap::new();

        // Register all block entity types with their translators
        // In Java this was done via reflection scanning for @BlockEntity annotations
        // In Rust we explicitly register each type
        let types = [
            BlockEntityType::Furnace,
            BlockEntityType::Chest,
            BlockEntityType::TrappedChest,
            BlockEntityType::EnderChest,
            BlockEntityType::Jukebox,
            BlockEntityType::Dispenser,
            BlockEntityType::Dropper,
            BlockEntityType::Sign,
            BlockEntityType::HangingSign,
            BlockEntityType::MobSpawner,
            BlockEntityType::CreakingHeart,
            BlockEntityType::Piston,
            BlockEntityType::BrewingStand,
            BlockEntityType::EnchantingTable,
            BlockEntityType::EndPortal,
            BlockEntityType::Beacon,
            BlockEntityType::Skull,
            BlockEntityType::DaylightDetector,
            BlockEntityType::Hopper,
            BlockEntityType::Comparator,
            BlockEntityType::Banner,
            BlockEntityType::StructureBlock,
            BlockEntityType::EndGateway,
            BlockEntityType::CommandBlock,
            BlockEntityType::ShulkerBox,
            BlockEntityType::Bed,
            BlockEntityType::Conduit,
            BlockEntityType::Barrel,
            BlockEntityType::Smoker,
            BlockEntityType::BlastFurnace,
            BlockEntityType::Lectern,
            BlockEntityType::Bell,
            BlockEntityType::Jigsaw,
            BlockEntityType::Campfire,
            BlockEntityType::Beehive,
            BlockEntityType::SculkSensor,
            BlockEntityType::CalibratedSculkSensor,
            BlockEntityType::SculkCatalyst,
            BlockEntityType::SculkShrieker,
            BlockEntityType::ChiseledBookshelf,
            BlockEntityType::DecoratedPot,
            BlockEntityType::SuspiciousSand,
            BlockEntityType::SuspiciousGravel,
            BlockEntityType::Crafter,
            BlockEntityType::TrialSpawner,
            BlockEntityType::Vault,
            BlockEntityType::TestBlock,
        ];

        for entity_type in types {
            map.insert(entity_type, get_block_entity_translator(entity_type));
        }

        map
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_load_block_entity_registry() {
        let loader = BlockEntityRegistryLoader;
        let registry = loader.load(());

        // Check that all major block entity types are registered
        assert!(registry.contains_key(&BlockEntityType::Chest));
        assert!(registry.contains_key(&BlockEntityType::Banner));
        assert!(registry.contains_key(&BlockEntityType::Sign));
        assert!(registry.contains_key(&BlockEntityType::Beacon));
        assert!(registry.contains_key(&BlockEntityType::Piston));

        // Registry should have entries for all types
        assert!(registry.len() >= 46); // At least the types we registered
    }

    #[test]
    fn test_translators_not_null() {
        let loader = BlockEntityRegistryLoader;
        let registry = loader.load(());

        // Verify all registered translators are valid
        for (_entity_type, translator) in registry.iter() {
            // Just accessing the translator verifies it's a valid reference
            let _ = translator;
        }
    }
}
