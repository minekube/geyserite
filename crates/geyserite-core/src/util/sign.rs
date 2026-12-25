//! Sign utilities for character width and text wrapping
//!
//! Ported from: org/geysermc/geyser/util/SignUtils.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/SignUtils.java
//!
//! Provides utilities for interacting with signs. Mainly deals with widths of each character.
//! Since Bedrock auto-wraps signs and Java does not, we have to take this into account when translating.

/// Maximum character width for regular signs in both Java and Bedrock
pub const SIGN_WIDTH_MAX: i32 = 90;

/// Maximum character width for hanging signs (narrower than regular signs)
pub const HANGING_SIGN_WIDTH_MAX: i32 = 60;

/// Gets the Minecraft font width of a character
///
/// Different characters have different widths in Minecraft's default font.
/// This is important for proper text wrapping when converting from Bedrock to Java.
pub fn get_character_width(c: char) -> i32 {
    match c {
        '!' | ',' | '.' | ':' | ';' | 'i' | '|' | '¡' => 2,
        '\'' | 'l' | 'ì' | 'í' => 3,
        ' ' | 'I' | '[' | ']' | 't' | '×' | 'ï' => 4,
        '"' | '(' | ')' | '*' | '<' | '>' | 'f' | 'k' | '{' | '}' => 5,
        '@' | '~' | '®' => 7,
        _ => 6, // Default width for most characters
    }
}

/// Gets the maximum width for a sign based on whether it's hanging
pub fn get_sign_width_max(hanging: bool) -> i32 {
    if hanging {
        HANGING_SIGN_WIDTH_MAX
    } else {
        SIGN_WIDTH_MAX
    }
}

/// Wraps sign text from Bedrock format (single string) to Java format (4 lines)
///
/// Bedrock sends sign text as a single string with newlines, while Java expects
/// exactly 4 separate lines. This function also handles proper word wrapping
/// based on character widths to match how Bedrock displays text.
///
/// # Arguments
/// * `text` - The raw sign text from Bedrock (may contain newlines)
/// * `hanging` - Whether this is a hanging sign (narrower width)
///
/// # Returns
/// An array of exactly 4 strings representing the Java sign lines
pub fn wrap_sign_text(text: &str, hanging: bool) -> [String; 4] {
    let width_max = get_sign_width_max(hanging);
    let mut lines: [String; 4] = Default::default();
    let mut current_line = String::new();
    let mut line_index = 0;
    let mut width_count = 0;

    for c in text.chars() {
        // Java measures UTF-16 code units
        let char_width = get_character_width(c) * c.len_utf16() as i32;
        width_count += char_width;

        // If we get a return in Bedrock, or go over the character width max, that signals to use
        // the next line.
        if c == '\n' || width_count > width_max {
            let went_over_max = width_count > width_max && c != '\n';
            width_count = 0;

            // Handle word wrapping
            let mut word: Option<String> = None;
            if went_over_max && line_index < 3 {
                // Try to wrap at the last space
                if let Some(space_index) = current_line.rfind(' ') {
                    word = Some(current_line[space_index + 1..].to_string());
                    current_line.truncate(space_index);
                }
            }

            lines[line_index] = std::mem::take(&mut current_line);
            line_index += 1;

            // Stop if we've filled all lines
            if line_index > 3 {
                break;
            }

            if went_over_max {
                // Apply wrapped word to new line
                if let Some(w) = word {
                    for wc in w.chars() {
                        width_count += get_character_width(wc) * wc.len_utf16() as i32;
                    }
                    current_line.push_str(&w);
                }
                // Add the current character that caused overflow
                current_line.push(c);
                width_count += char_width;
            }
        } else {
            current_line.push(c);
        }
    }

    // Don't forget the last line
    if line_index < 4 {
        lines[line_index] = current_line;
    }

    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_character_widths() {
        assert_eq!(get_character_width('!'), 2);
        assert_eq!(get_character_width('l'), 3);
        assert_eq!(get_character_width(' '), 4);
        assert_eq!(get_character_width('*'), 5);
        assert_eq!(get_character_width('a'), 6); // Default
        assert_eq!(get_character_width('@'), 7);
    }

    #[test]
    fn test_sign_width_max() {
        assert_eq!(get_sign_width_max(false), 90);
        assert_eq!(get_sign_width_max(true), 60);
    }

    #[test]
    fn test_simple_wrap() {
        let text = "Hello";
        let lines = wrap_sign_text(text, false);
        assert_eq!(lines[0], "Hello");
        assert_eq!(lines[1], "");
        assert_eq!(lines[2], "");
        assert_eq!(lines[3], "");
    }

    #[test]
    fn test_newline_wrap() {
        let text = "Line1\nLine2\nLine3\nLine4";
        let lines = wrap_sign_text(text, false);
        assert_eq!(lines[0], "Line1");
        assert_eq!(lines[1], "Line2");
        assert_eq!(lines[2], "Line3");
        assert_eq!(lines[3], "Line4");
    }

    #[test]
    fn test_wraps_when_the_width_is_exceeded() {
        // 15 letters are exactly 90 wide
        let lines = wrap_sign_text(&"a".repeat(16), false);
        assert_eq!(lines[..2], ["a".repeat(15), "a".to_string()]);
        // Emojis are two characters in Java
        let lines = wrap_sign_text(&"😀".repeat(8), false);
        assert_eq!(lines[..2], ["😀".repeat(7), "😀".to_string()]);
    }

    #[test]
    fn test_wrapped_words_with_emojis_keep_their_width() {
        // Five emojis move to the second line, and count there with their 12 pixels each
        let text = format!("aaa {}", "😀".repeat(8));
        let lines = wrap_sign_text(&text, false);
        assert_eq!(lines[..3], ["aaa".to_string(), "😀".repeat(7), "😀".to_string()]);
    }

    #[test]
    fn test_overflow_lines_discarded() {
        let text = "Line1\nLine2\nLine3\nLine4\nLine5";
        let lines = wrap_sign_text(text, false);
        assert_eq!(lines[0], "Line1");
        assert_eq!(lines[1], "Line2");
        assert_eq!(lines[2], "Line3");
        assert_eq!(lines[3], "Line4");
        // Line5 is discarded
    }
}
