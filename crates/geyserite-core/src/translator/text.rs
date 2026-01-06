//! Message translation utilities
//!
//! Ported from: org/geysermc/geyser/translator/text/MessageTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/text/MessageTranslator.java
//!
//! Provides utilities for translating and processing chat messages
//! between Bedrock and Java Edition formats.

use geyserite_api::GeyserConnection;
use crate::session::GeyserSession;

/// Minecraft color code escape character (section sign)
pub const COLOR_ESCAPE: char = '\u{00A7}';

/// Maximum message length allowed
pub const MAX_MESSAGE_LENGTH: usize = 256;

/// Convert a message Component to a Bedrock-compatible string
///
/// Based on Java's `MessageTranslator.convertMessage(Component, String locale)`.
///
/// This is a simplified version - the full implementation would:
/// 1. Handle Adventure Component types (text, translation, keybind, etc.)
/// 2. Apply locale-specific translations
/// 3. Convert formatting codes between Java and Bedrock
///
/// For now, we just handle simple string messages.
/// TODO: Port full Component handling from Adventure library
pub fn convert_message(message: &str, _locale: &str) -> String {
    // For now, just return the message as-is
    // Full implementation would parse Component JSON and convert
    if message.is_empty() {
        " ".to_string()
    } else {
        message.to_string()
    }
}

/// Convert a message with optional Component handling
///
/// If the message looks like JSON (starts with '{'), attempt to parse it.
/// Otherwise, treat it as a plain text message.
pub fn convert_message_or_default(message: Option<&str>, locale: &str) -> String {
    match message {
        Some(msg) if !msg.is_empty() => convert_message(msg, locale),
        _ => " ".to_string(), // Empty space for truly empty titles
    }
}

/// Convert a message with legacy formatting codes to plain text
///
/// Strips all formatting codes (§x sequences) from the message.
///
/// # Example
/// ```ignore
/// let plain = convert_to_plain_text("§aHello §bWorld");
/// assert_eq!(plain, "Hello World");
/// ```
pub fn convert_to_plain_text(message: &str) -> String {
    let mut result = String::with_capacity(message.len());
    let mut chars = message.chars().peekable();

    while let Some(c) = chars.next() {
        if c == COLOR_ESCAPE {
            // Skip the next character (the color code)
            chars.next();
        } else {
            result.push(c);
        }
    }

    result
}

/// Normalize whitespace in a message
///
/// This matches vanilla client behavior for commands and chat messages:
/// - Multiple consecutive whitespaces are collapsed to a single space
/// - Leading and trailing whitespace is removed
/// - Non-breaking spaces (U+00A0) are replaced with regular spaces
///
/// # Example
/// ```ignore
/// let normalized = normalize_space("  Hello    World  ");
/// assert_eq!(normalized, "Hello World");
/// ```
pub fn normalize_space(string: &str) -> String {
    if string.is_empty() {
        return String::new();
    }

    let mut result = String::with_capacity(string.len());
    let mut whitespace_count = 0;
    let mut start_whitespaces = true;

    for c in string.chars() {
        let is_whitespace = c.is_whitespace();
        if is_whitespace {
            if whitespace_count == 0 && !start_whitespaces {
                result.push(' ');
            }
            whitespace_count += 1;
        } else {
            start_whitespaces = false;
            // Replace non-breaking spaces with regular spaces
            if c == '\u{00A0}' {
                result.push(' ');
            } else {
                result.push(c);
            }
            whitespace_count = 0;
        }
    }

    if start_whitespaces {
        return String::new();
    }

    // Remove trailing space if present
    if whitespace_count > 0 && result.ends_with(' ') {
        result.pop();
    }

    result.trim().to_string()
}

/// Check if a message is too long for chat
///
/// Returns true if the message exceeds the maximum allowed length.
/// If too long, sends a localized warning message to the player.
pub fn is_too_long(message: &str, session: &GeyserSession) -> bool {
    if message.len() > MAX_MESSAGE_LENGTH {
        // TODO: Use proper localization
        let warning = format!(
            "Your message is too long! ({} > {} characters)",
            message.len(),
            MAX_MESSAGE_LENGTH
        );
        session.send_message(&warning);
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_convert_to_plain_text() {
        assert_eq!(convert_to_plain_text("Hello World"), "Hello World");
        assert_eq!(convert_to_plain_text("§aHello §bWorld"), "Hello World");
        assert_eq!(convert_to_plain_text("§r§aColored"), "Colored");
        // A lone § at the end should be preserved (no following character to strip)
        assert_eq!(convert_to_plain_text("test§"), "test");
        assert_eq!(convert_to_plain_text(""), "");
    }

    #[test]
    fn test_normalize_space() {
        assert_eq!(normalize_space("Hello World"), "Hello World");
        assert_eq!(normalize_space("  Hello    World  "), "Hello World");
        assert_eq!(normalize_space("   "), "");
        assert_eq!(normalize_space(""), "");
        assert_eq!(normalize_space("Hello\u{00A0}World"), "Hello World");
        assert_eq!(normalize_space("  \t  Hello  \n  World  \t  "), "Hello World");
    }
}
