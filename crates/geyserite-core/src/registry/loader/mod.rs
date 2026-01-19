//! Registry loaders - load registries from various sources
//!
//! Ported from: org/geysermc/geyser/registry/loader/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/registry/loader

pub mod block_entity_registry_loader;
pub mod particle_types_registry_loader;
pub mod potion_mix_registry_loader;
pub mod provider_registry_loader;
pub mod registry_loader;
pub mod registry_loaders;
pub mod resource_pack_loader;
pub mod sound_events_registry_loader;

pub use block_entity_registry_loader::BlockEntityRegistryLoader;
pub use particle_types_registry_loader::{ParticleMapping, ParticleTypesRegistryLoader};
pub use potion_mix_registry_loader::{PotionMixData, PotionMixRegistryLoader};
pub use provider_registry_loader::ProviderRegistryLoader;
pub use registry_loader::{load_registry, RegistryLoader};
pub use registry_loaders::RegistryLoaders;
pub use resource_pack_loader::ResourcePackLoader;
pub use sound_events_registry_loader::{LevelEventTranslator, SoundEventsRegistryLoader};
