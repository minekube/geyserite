//! Custom block definitions
//!
//! Ported from: org/geysermc/geyser/api/block/custom/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/api/src/main/java/org/geysermc/geyser/api/block/custom

pub mod component;
pub mod data;
pub mod geometry_component;
pub mod nonvanilla;

pub use component::{BoxComponent, CollisionBox, CollisionType, SelectionBox};
pub use data::{
    BlockFace, CreativeCategory, CustomBlockComponents, CustomBlockData, CustomBlockDataBuilder,
    CustomBlockPermutation, CustomBlockProperty, CustomBlockState, MaterialInstance,
    PlacementCondition, PlacementFilter, PropertyType, PropertyValue, RenderMethod, Transformation,
};
pub use geometry_component::{GeometryComponent, GeometryComponentBuilder};
pub use nonvanilla::{JavaBlockState, JavaBlockStateBuilder, JavaBlockStateImpl, JavaBoundingBox};
