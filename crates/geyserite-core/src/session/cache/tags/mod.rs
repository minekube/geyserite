//! Tag definitions for blocks, items, etc.
//!
//! Ported from: org/geysermc/geyser/session/cache/tags/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/session/cache/tags

pub mod block_tag;
pub mod dialog;
pub mod geyser_holder_set;
pub mod item_tag;
pub mod tag;

pub use block_tag::{BlockTag, ALL_BLOCK_TAGS};
pub use dialog::{DialogTag, DialogTagType};
pub use geyser_holder_set::GeyserHolderSet;
pub use item_tag::{ItemTag, ALL_ITEM_TAGS};
pub use tag::Tag;
