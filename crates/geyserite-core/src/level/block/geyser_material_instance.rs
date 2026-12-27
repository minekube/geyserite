//! Geyser material instance implementation
//!
//! Ported from: org/geysermc/geyser/level/block/GeyserMaterialInstance.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/GeyserMaterialInstance.java

// In the Rust port, MaterialInstance is defined as a concrete type in the API crate,
// not as a trait. This file re-exports it for compatibility with the Java structure.
pub use geyserite_api::block::custom::component::{
    MaterialInstance as GeyserMaterialInstance, MaterialInstanceBuilder as GeyserMaterialInstanceBuilder,
};
