//! Block utilities
//!
//! Contains block-related utilities like block state value extraction and block types.

pub mod block_state_values;
pub mod custom_block_components;
pub mod fluid;
pub mod geyser_custom_block_data;
pub mod geyser_custom_block_state;
pub mod geyser_geometry_component;
pub mod geyser_java_block_state;
pub mod geyser_material_instance;
pub mod geyser_non_vanilla_custom_block_data;
pub mod java_block;
pub mod property;
pub mod update;

pub use block_state_values::{
    can_piston_destroy_block, can_piston_move_block, get_fluid, get_lava_height, get_lava_level,
    get_slipperiness, get_water_height, get_water_level, is_block_attached, is_block_sticky,
    is_waterlogged,
};
pub use custom_block_components::{GeyserCustomBlockComponents, GeyserCustomBlockComponentsBuilder};
pub use fluid::Fluid;
pub use geyser_custom_block_data::{GeyserCustomBlockData, GeyserCustomBlockDataBuilder};
pub use geyser_custom_block_state::{GeyserCustomBlockState, GeyserCustomBlockStateBuilder};
pub use geyser_geometry_component::GeyserGeometryComponent;
pub use geyser_java_block_state::GeyserJavaBlockState;
pub use geyser_material_instance::{GeyserMaterialInstance, GeyserMaterialInstanceBuilder};
pub use geyser_non_vanilla_custom_block_data::{GeyserNonVanillaCustomBlockData, GeyserNonVanillaCustomBlockDataBuilder};
pub use property::{BasicEnumProperty, ChestType, FrontAndTop, Property};
pub use java_block::{BlockClass, BlockState, JavaBlock};
