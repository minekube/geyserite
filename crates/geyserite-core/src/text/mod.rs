//! Text and locale handling
//!
//! Ported from: org/geysermc/geyser/text/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/text
//!
//! This module provides:
//! - MinecraftLocale: Minecraft's translation strings (downloaded/bundled .json)
//! - GeyserLocale: Geyser's own UI/logging strings (.properties)

pub mod geyser_locale;
pub mod minecraft_locale;

pub use geyser_locale::GeyserLocale;
pub use minecraft_locale::MinecraftLocale;
