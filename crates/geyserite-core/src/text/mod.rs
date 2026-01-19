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
//! - DummyLegacyHoverEventSerializer: Legacy hover event handling

pub mod asterisk;
pub mod chat_color;
pub mod chat_decoration;
pub mod geyser_locale;
pub mod legacy_hover;
pub mod minecraft_locale;
pub mod minecraft_translation_registry;

pub use asterisk::{
    censor_if_sensitive, is_sensitive_ip, set_show_sensitive, show_sensitive,
    NON_SENSITIVE_ADDRESSES,
};
pub use chat_color::{
    chat_color_for, color_display_order, strip_color, to_ansi, TeamColor, AQUA, BLACK, BLUE, BOLD,
    DARK_AQUA, DARK_BLUE, DARK_GRAY, DARK_GREEN, DARK_PURPLE, DARK_RED, ESCAPE, GOLD, GRAY, GREEN,
    ITALIC, LIGHT_PURPLE, OBFUSCATED, RED, RESET, STRIKETHROUGH, UNDERLINE, WHITE, YELLOW,
};
pub use chat_decoration::{ChatDecoration, ChatParameter, ChatType, Style, get_style_from_nbt};
pub use geyser_locale::GeyserLocale;
pub use legacy_hover::{DummyLegacyHoverEventSerializer, ShowEntity, ShowItem};
pub use minecraft_locale::MinecraftLocale;
pub use minecraft_translation_registry::MinecraftTranslationRegistry;
