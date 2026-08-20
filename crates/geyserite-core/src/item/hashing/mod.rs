//! Item hashing utilities
//!
//! Ported from: org/geysermc/geyser/item/hashing/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/item/hashing
//!
//! See `data_component_hashers.rs` for exactly what subset of Java's hashing system is
//! ported here versus deferred, and why.

pub mod data;
pub mod data_component_hashers;
pub mod encoder;

pub use data::FireworkExplosionShape;
pub use data_component_hashers::hash_stack;
