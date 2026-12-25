//! What reads the resources of the registries
//!
//! Only loaders that more than one registry could use, or that do more than reading a file, are in
//! here. Every registry reads its other resources itself.

pub mod potion_mix_registry_loader;
pub mod resource_pack_loader;
pub mod waypoint_style_loader;

pub use potion_mix_registry_loader::PotionMixRegistryLoader;
pub use resource_pack_loader::ResourcePackLoader;
pub use waypoint_style_loader::WaypointStyleLoader;
