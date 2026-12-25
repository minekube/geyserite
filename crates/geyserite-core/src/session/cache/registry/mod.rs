//! Java registry system
//!
//! Ported from: org/geysermc/geyser/session/cache/registry/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/session/cache/registry

mod java_registries;
mod java_registry;
mod java_registry_key;
mod java_registry_provider;
pub mod registry_defaults;
mod registry_entry_context;
mod simple_java_registry;
mod tag;

pub use java_registries::JavaRegistries;
pub use java_registry::JavaRegistry;
pub use java_registry_key::{JavaRegistryKey, RegistryCacheLookup, RegistryLookup};
pub use java_registry_provider::JavaRegistryProvider;
pub use registry_entry_context::RegistryEntryContext;
pub use simple_java_registry::SimpleJavaRegistry;
pub use tag::Tag;

// Re-export RegistryEntryData from the registry_cache module
pub use super::registry_cache::RegistryEntryData;
