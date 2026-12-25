//! Hashes of item components
//!
//! A click tells the server what the slots look like now. Since 1.21.5 that has a hash of every
//! component instead of the component itself. If a hash is wrong the server sends the slot again.

mod component_hasher;
pub mod data;
pub mod data_component_hashers;
mod encoder;
mod map_hasher;
mod registry_hasher;

pub use data::FireworkExplosionShape;
pub use data_component_hashers::hash_stack;
