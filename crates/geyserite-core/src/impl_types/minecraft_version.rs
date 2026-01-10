//! Minecraft version implementation
//!
//! Ported from: org/geysermc/geyser/impl/MinecraftVersionImpl.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/impl/MinecraftVersionImpl.java
//!
//! Note: In Java, MinecraftVersionImpl is a record implementing the MinecraftVersion interface.
//! In Rust, we've combined them into a single MinecraftVersion struct in the API crate,
//! so this is just a type alias for compatibility.

pub use geyserite_api::util::MinecraftVersion as MinecraftVersionImpl;
