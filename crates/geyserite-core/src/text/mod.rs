//! Text and locale handling
//!
//! Ported from: org/geysermc/geyser/text/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/text
//!
//! This module provides:
//! - MinecraftLocale: Minecraft's translation strings (downloaded/bundled .json)
//! - GeyserLocale: Geyser's own UI/logging strings (.properties)
//! - AsteriskSerializer: Censors sensitive IP addresses
//! - ChatColor: Minecraft color codes

pub mod asterisk;
pub mod chat_color;
pub mod chat_decoration;
pub mod geyser_locale;
pub mod limited;
pub mod minecraft_locale;
pub mod minecraft_translation_registry;
mod translations;

pub use chat_color::{
    chat_color_for, color_display_order, strip_color, to_ansi, TeamColor, AQUA, BLACK, BLUE, BOLD,
    DARK_AQUA, DARK_BLUE, DARK_GRAY, DARK_GREEN, DARK_PURPLE, DARK_RED, ESCAPE, GOLD, GRAY, GREEN,
    ITALIC, LIGHT_PURPLE, OBFUSCATED, RED, RESET, STRIKETHROUGH, UNDERLINE, WHITE, YELLOW,
};
pub use geyser_locale::GeyserLocale;
pub use limited::Limited;
pub use minecraft_locale::{LanguageOfPlayer, MinecraftLocale};
pub use minecraft_translation_registry::MinecraftTranslationRegistry;
