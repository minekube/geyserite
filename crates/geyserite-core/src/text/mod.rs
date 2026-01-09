//! Text and locale handling
//!
//! Ported from: org/geysermc/geyser/text/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/text
//!
//! This module provides:
//! - MinecraftLocale: Minecraft's translation strings (downloaded/bundled .json)
//! - GeyserLocale: Geyser's own UI/logging strings (.properties)
//! - AsteriskSerializer: Censors sensitive IP addresses

pub mod asterisk;
pub mod geyser_locale;
pub mod minecraft_locale;

pub use asterisk::{
    censor_if_sensitive, is_sensitive_ip, set_show_sensitive, show_sensitive,
    NON_SENSITIVE_ADDRESSES,
};
pub use geyser_locale::GeyserLocale;
pub use minecraft_locale::MinecraftLocale;
