//! The components of custom blocks, which are a type of the API like the materials and geometries
//!
//! Ported from: org/geysermc/geyser/level/block/GeyserCustomBlockComponents.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/GeyserCustomBlockComponents.java

pub use geyserite_api::block::custom::component::{
    CustomBlockComponentsBuilder as GeyserCustomBlockComponentsBuilder,
    CustomBlockComponentsImpl as GeyserCustomBlockComponents,
};
