//! What the server says about its registries

mod java_registry_tag_cache;
pub mod registry_defaults;
mod tag_cache;

pub use java_registry_tag_cache::JavaRegistryTagCache;
pub use tag_cache::{EnchantmentTags, TagCache, Tags};
