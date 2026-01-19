//! Registry type definitions
//!
//! Ported from: org/geysermc/geyser/registry/type/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/registry/type

pub mod block_mappings;
pub mod geyser_bedrock_block;
pub mod geyser_mapping_item;
pub mod item_mapping;
pub mod item_mappings;
pub mod non_vanilla_item_registration;
pub mod palette_item;
pub mod particle_mapping;
pub mod sound_mapping;
pub mod trim_recipe;
pub mod util_mappings;

pub use block_mappings::{BedrockBlockDefinition, BlockMappings, BlockStateValue};
pub use geyser_bedrock_block::GeyserBedrockBlock;
pub use geyser_mapping_item::GeyserMappingItem;
pub use item_mapping::{
    BedrockBlockDefinition as ItemBlockDefinition, BedrockItemDefinition, BlockDefinition,
    ItemDefinition, ItemMapping, ItemMappingBuilder, JavaItemRef,
};
pub use item_mappings::{CustomBlockData, ItemMappings, ItemMappingsBuilder, StoredItemMappings};
pub use non_vanilla_item_registration::NonVanillaItemRegistration;
pub use palette_item::PaletteItem;
pub use particle_mapping::ParticleMapping;
pub use sound_mapping::SoundMapping;
pub use trim_recipe::TrimRecipe;
pub use util_mappings::{UtilMappings, UtilMappingsLoader};
