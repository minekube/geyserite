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
        let char_width = get_character_width(c);
        width_count += char_width;

        // If we hit a newline or reach/exceed width, move to next line. Matches Java's fix
        // (GeyserMC/Geyser@ed5438628, "Sign line breaks occurs at a width of 90, stop before"):
        // a character is only appended while the cumulative width stays strictly below the max,
        // not merely at-or-below it, so wrapping now happens one character sooner.
        if c == '\n' || width_count >= width_max {
            let went_over_max = width_count >= width_max && c != '\n';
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
                        width_count += get_character_width(wc);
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
    fn test_wraps_when_width_reaches_max_not_only_when_it_exceeds() {
        // Matches GeyserMC/Geyser@ed5438628 ("Sign line breaks occurs at a width of 90, stop
        // before"): a character is appended only while the cumulative width stays strictly below
        // the max. 15 'a's (width 6 each) sum to exactly 90 (SIGN_WIDTH_MAX) - the 15th char must
        // wrap to the next line rather than fit on the first, since 90 is not < 90.
        let text = "a".repeat(15);
        let lines = wrap_sign_text(&text, false);
        assert_eq!(lines[0], "a".repeat(14));
        assert_eq!(lines[1], "a");
    }

    #[test]
    fn test_does_not_wrap_one_character_below_max() {
        // 14 'a's sum to 84, strictly below 90 - should all fit on one line.
        let text = "a".repeat(14);
        let lines = wrap_sign_text(&text, false);
        assert_eq!(lines[0], text);
        assert_eq!(lines[1], "");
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
