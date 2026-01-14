//! Sign utilities
//!
//! Ported from: org/geysermc/geyser/util/SignUtils.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/SignUtils.java

/// Provides utilities for interacting with signs
///
/// Mainly deals with the widths of each character. Since Bedrock auto-wraps signs
/// and Java does not, we have to take this into account when translating signs.
pub struct SignUtils;

impl SignUtils {
    /// The maximum character width that a non-hanging sign can hold in both Java and Bedrock
    pub const SIGN_WIDTH_MAX: i32 = 90;

    /// The maximum character width that a hanging sign can hold in both Java and Bedrock
    ///
    /// Hanging signs are narrower than regular signs.
    pub const HANGING_SIGN_WIDTH_MAX: i32 = 60;

    /// Gets the Minecraft width of a character
    ///
    /// # Arguments
    /// * `c` - Character to determine width for
    ///
    /// # Returns
    /// Width of the character in Minecraft font units
    pub fn get_character_width(c: char) -> i32 {
        match c {
            '!' | ',' | '.' | ':' | ';' | 'i' | '|' | '¡' => 2,
            '\'' | 'l' | 'ì' | 'í' => 3,
            ' ' | 'I' | '[' | ']' | 't' | '×' | 'ï' => 4,
            '"' | '(' | ')' | '*' | '<' | '>' | 'f' | 'k' | '{' | '}' => 5,
            '@' | '~' | '®' => 7,
            _ => 6,
        }
    }

    /// Gets the maximum width for a sign
    ///
    /// # Arguments
    /// * `hanging` - Whether this is a hanging sign
    ///
    /// # Returns
    /// Maximum character width for the sign type
    pub fn get_sign_width_max(hanging: bool) -> i32 {
        if hanging {
            Self::HANGING_SIGN_WIDTH_MAX
        } else {
            Self::SIGN_WIDTH_MAX
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_character_widths() {
        // Width 2 characters
        assert_eq!(SignUtils::get_character_width('!'), 2);
        assert_eq!(SignUtils::get_character_width('i'), 2);
        assert_eq!(SignUtils::get_character_width('.'), 2);

        // Width 3 characters
        assert_eq!(SignUtils::get_character_width('\''), 3);
        assert_eq!(SignUtils::get_character_width('l'), 3);

        // Width 4 characters
        assert_eq!(SignUtils::get_character_width(' '), 4);
        assert_eq!(SignUtils::get_character_width('I'), 4);
        assert_eq!(SignUtils::get_character_width('t'), 4);

        // Width 5 characters
        assert_eq!(SignUtils::get_character_width('('), 5);
        assert_eq!(SignUtils::get_character_width('f'), 5);

        // Width 6 (default)
        assert_eq!(SignUtils::get_character_width('a'), 6);
        assert_eq!(SignUtils::get_character_width('z'), 6);
        assert_eq!(SignUtils::get_character_width('A'), 6);

        // Width 7 characters
        assert_eq!(SignUtils::get_character_width('@'), 7);
        assert_eq!(SignUtils::get_character_width('~'), 7);
    }

    #[test]
    fn test_sign_width_max() {
        assert_eq!(SignUtils::get_sign_width_max(false), SignUtils::SIGN_WIDTH_MAX);
        assert_eq!(SignUtils::get_sign_width_max(true), SignUtils::HANGING_SIGN_WIDTH_MAX);
        assert_eq!(SignUtils::SIGN_WIDTH_MAX, 90);
        assert_eq!(SignUtils::HANGING_SIGN_WIDTH_MAX, 60);
    }

    #[test]
    fn test_sign_text_width() {
        // Calculate total width of a simple string
        let text = "Hello";
        let total_width: i32 = text.chars().map(SignUtils::get_character_width).sum();
        // H=6, e=6, l=3, l=3, o=6 = 24
        assert_eq!(total_width, 24);
    }
}
