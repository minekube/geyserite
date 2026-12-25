//! Registry type definitions
//!
//! Ported from: org/geysermc/geyser/registry/type/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/registry/type

pub mod geyser_bedrock_block;
pub mod geyser_mapping_item;
pub mod non_vanilla_item_registration;
pub mod palette_item;
pub mod sound_mapping;
pub mod util_mappings;

pub use geyser_bedrock_block::GeyserBedrockBlock;
pub use geyser_mapping_item::GeyserMappingItem;
pub use non_vanilla_item_registration::{java_item_id, java_item_identifier, NonVanillaItem};
pub use palette_item::PaletteItem;
pub use sound_mapping::SoundMapping;
pub use util_mappings::{UtilMappings, UtilMappingsLoader};
