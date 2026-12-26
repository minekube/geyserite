//! Enchantment system
//!
//! Ported from: org/geysermc/geyser/item/enchantment/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/item/enchantment

#[expect(clippy::module_inception, reason = "the class of Java has the same name as its package")]
pub mod enchantment;

pub use enchantment::Enchantment;
