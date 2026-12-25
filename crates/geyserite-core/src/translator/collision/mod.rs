//! What a player can stand on and bump into
//!
//! Some blocks are a bit taller or thinner on one of the two editions. The files in [`fixes`]
//! correct where a player next to such a block is, so that Java doesn't think they are stuck in it.

pub mod block_collision;
pub mod fixes;

pub use block_collision::BlockCollision;
