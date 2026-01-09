//! Registry loaders
//!
//! Ported from: org/geysermc/geyser/registry/loader/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/registry/loader

pub mod biome;
pub mod collision;
pub mod sound;

pub use biome::{load_biome_identifiers, load_default_biome_identifiers, BiomeLoadError};
pub use collision::{BlockCollision, BoundingBox, CollisionInfo, CollisionLoadError, load_default_collisions};
pub use sound::{SoundLoadError, load_sounds, load_default_sounds};
