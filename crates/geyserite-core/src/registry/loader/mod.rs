//! Registry loaders - load registries from various sources
//!
//! Ported from: org/geysermc/geyser/registry/loader/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/registry/loader

pub mod registry_loader;

pub use registry_loader::{load_registry, RegistryLoader};
