//! Session caches
//!
//! Ported from: org/geysermc/geyser/session/cache/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/session/cache

mod chunk_cache;
mod entity_cache;

pub use chunk_cache::ChunkCache;
pub use entity_cache::EntityCache;

// TODO: Add remaining caches
// pub use form_cache::FormCache;
// pub use inventory_cache::InventoryCache;
// pub use tag_cache::TagCache;
// pub use world_cache::WorldCache;
