//! Block utilities
//!
//! Contains block-related utilities like block state value extraction and block types.

pub mod block_state_values;
pub mod blocks;
pub mod cauldron_block;
pub mod chest_block;
pub mod custom_block_components;
pub mod door_block;
pub mod entity;
pub mod skull_block;
pub mod fluid;
pub mod geyser_custom_block_data;
pub mod geyser_custom_block_property;
pub mod geyser_custom_block_state;
pub mod geyser_geometry_component;
pub mod geyser_java_block_state;
pub mod geyser_material_instance;
pub mod geyser_non_vanilla_custom_block_data;
pub mod property;
pub mod r#type;
pub mod types;

pub use block_state_values::{
    contains_lava, contains_water, get_lava_height, get_lava_level, get_slipperiness,
    can_piston_destroy_block, can_piston_move_block, get_water_height, get_water_level,
    is_block_attached, is_block_sticky, is_piston, is_sticky_piston, is_waterlogged,
    DEFAULT_SLIPPERINESS, LAVA_LEVEL_FULL, LAVA_LEVEL_MAX, LAVA_LEVEL_NONE, WATER_LEVEL_FULL,
    WATER_LEVEL_MAX, WATER_LEVEL_NONE,
};
pub use custom_block_components::{GeyserCustomBlockComponents, GeyserCustomBlockComponentsBuilder};
pub use fluid::Fluid;
pub use geyser_custom_block_data::{GeyserCustomBlockData, GeyserCustomBlockDataBuilder};
pub use geyser_custom_block_property::GeyserCustomBlockProperty;
pub use geyser_custom_block_state::{GeyserCustomBlockState, GeyserCustomBlockStateBuilder};
pub use geyser_geometry_component::GeyserGeometryComponent;
pub use geyser_java_block_state::GeyserJavaBlockState;
pub use geyser_material_instance::{GeyserMaterialInstance, GeyserMaterialInstanceBuilder};
pub use geyser_non_vanilla_custom_block_data::{GeyserNonVanillaCustomBlockData, GeyserNonVanillaCustomBlockDataBuilder};
pub use property::{BasicEnumProperty, ChestType, FrontAndTop, Property};
pub use cauldron_block::{BedrockChunkWantsBlockEntityTag, CauldronBlock};
pub use chest_block::ChestBlock;
pub use door_block::DoorBlock;
pub use skull_block::{SkullBlock, SkullType};
pub use types::{
    BannerBlock, BedBlock, Block, BlockBuilder, BlockState, ButtonBlock, DyeColor, FenceGateBlock,
    FlowerPotBlock, PistonBlock, PressurePlateBlock, SlabBlock, StairsBlock, TrapdoorBlock,
    WallSkullBlock, WaterBlock,
};
