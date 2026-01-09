//! Registry loaders
//!
//! Ported from: org/geysermc/geyser/registry/loader/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/registry/loader

pub mod biome;

pub use biome::{load_biome_identifiers, load_default_biome_identifiers, BiomeLoadError};
