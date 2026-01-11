//! Implementation types
//!
//! Ported from: org/geysermc/geyser/impl/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/impl

pub mod identifier_impl;
pub mod minecraft_version;

pub use identifier_impl::IdentifierImpl;
pub use minecraft_version::MinecraftVersionImpl;
