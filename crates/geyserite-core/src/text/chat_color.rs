//! Chat color codes and formatting
//!
//! Ported from: org/geysermc/geyser/text/ChatColor.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/text/ChatColor.java

/// Section sign escape character for Minecraft formatting
pub const ESCAPE: char = '§';

// Color codes
pub const BLACK: &str = "§0";
pub const DARK_BLUE: &str = "§1";
pub const DARK_GREEN: &str = "§2";
pub const DARK_AQUA: &str = "§3";
pub const DARK_RED: &str = "§4";
pub const DARK_PURPLE: &str = "§5";
pub const GOLD: &str = "§6";
pub const GRAY: &str = "§7";
pub const DARK_GRAY: &str = "§8";
pub const BLUE: &str = "§9";
pub const GREEN: &str = "§a";
pub const AQUA: &str = "§b";
pub const RED: &str = "§c";
pub const LIGHT_PURPLE: &str = "§d";
pub const YELLOW: &str = "§e";
pub const WHITE: &str = "§f";

// Format codes
pub const OBFUSCATED: &str = "§k";
pub const BOLD: &str = "§l";
pub const STRIKETHROUGH: &str = "§m";
pub const UNDERLINE: &str = "§n";
pub const ITALIC: &str = "§o";
pub const RESET: &str = "§r";

/// ANSI reset code
pub const ANSI_RESET: &str = "\x1b[0m";

/// Team color enumeration (matches Java TeamColor)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TeamColor {
    Black,
    DarkBlue,
    DarkGreen,
    DarkAqua,
    DarkRed,
    DarkPurple,
    Gold,
    Gray,
    DarkGray,
    Blue,
    Green,
    Aqua,
    Red,
    LightPurple,
    Yellow,
    White,
    Obfuscated,
    Bold,
    Strikethrough,
    Underlined,
    Italic,
    Reset,
}

/// Convert chat color codes to terminal ANSI colors
pub fn to_ansi(input: &str) -> String {
    let mut result = input.to_string();
    
    // Format codes first
    result = result.replace(BOLD, "\x1b[1m");
    result = result.replace(OBFUSCATED, "\x1b[5m");
    result = result.replace(ITALIC, "\x1b[3m");
    result = result.replace(UNDERLINE, "\x1b[4m");
    result = result.replace(STRIKETHROUGH, "\x1b[9m");
    result = result.replace(RESET, ANSI_RESET);
    
    // Color codes
    result = result.replace(BLACK, "\x1b[0;30m");
    result = result.replace(DARK_BLUE, "\x1b[0;34m");
    result = result.replace(DARK_GREEN, "\x1b[0;32m");
    result = result.replace(DARK_AQUA, "\x1b[0;36m");
    result = result.replace(DARK_RED, "\x1b[0;31m");
    result = result.replace(DARK_PURPLE, "\x1b[0;35m");
    result = result.replace(GOLD, "\x1b[0;33m");
    result = result.replace(GRAY, "\x1b[0;37m");
    result = result.replace(DARK_GRAY, "\x1b[30;1m");
    result = result.replace(BLUE, "\x1b[34;1m");
    result = result.replace(GREEN, "\x1b[32;1m");
    result = result.replace(AQUA, "\x1b[36;1m");
    result = result.replace(RED, "\x1b[31;1m");
    result = result.replace(LIGHT_PURPLE, "\x1b[35;1m");
    result = result.replace(YELLOW, "\x1b[33;1m");
    result = result.replace(WHITE, "\x1b[37;1m");
    
    result
}

/// Get color code by display order index (for Bedrock)
pub fn color_display_order(index: usize) -> &'static str {
    match index {
        0 => BLACK,
        1 => DARK_BLUE,
        2 => DARK_GREEN,
        3 => DARK_AQUA,
        4 => DARK_RED,
        5 => DARK_PURPLE,
        6 => GOLD,
        7 => GRAY,
        8 => DARK_GRAY,
        9 => BLUE,
        10 => GREEN,
        11 => AQUA,
        12 => RED,
        13 => LIGHT_PURPLE,
        14 => YELLOW,
        15 => WHITE,
        16 => OBFUSCATED,
        17 => BOLD,
        _ => ITALIC,
    }
}

/// Get chat color for a team color
/// Note: strikethrough and underlined do not exist on Bedrock
pub fn chat_color_for(team_color: TeamColor) -> &'static str {
    match team_color {
        TeamColor::Black => BLACK,
        TeamColor::DarkBlue => DARK_BLUE,
        TeamColor::DarkGreen => DARK_GREEN,
        TeamColor::DarkAqua => DARK_AQUA,
        TeamColor::DarkRed => DARK_RED,
        TeamColor::DarkPurple => DARK_PURPLE,
        TeamColor::Gold => GOLD,
        TeamColor::Gray => GRAY,
        TeamColor::DarkGray => DARK_GRAY,
        TeamColor::Blue => BLUE,
        TeamColor::Green => GREEN,
        TeamColor::Aqua => AQUA,
        TeamColor::Red => RED,
        TeamColor::LightPurple => LIGHT_PURPLE,
        TeamColor::Yellow => YELLOW,
        TeamColor::White => WHITE,
        TeamColor::Obfuscated => OBFUSCATED,
        TeamColor::Bold => BOLD,
        TeamColor::Strikethrough | TeamColor::Underlined => "",
        TeamColor::Italic => ITALIC,
        TeamColor::Reset => RESET,
    }
}

/// Strip all color codes from a string
pub fn strip_color(input: &str) -> String {
    let mut result = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    
    while let Some(c) = chars.next() {
        if c == ESCAPE {
            // Skip the next character (the color code)
            chars.next();
        } else {
            result.push(c);
        }
    }
    
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_color_codes() {
        assert_eq!(BLACK, "§0");
        assert_eq!(RESET, "§r");
    }

    #[test]
    fn test_to_ansi() {
        let input = format!("{}Hello {}World", RED, GREEN);
        let output = to_ansi(&input);
        assert!(output.contains("\x1b[31;1m"));
        assert!(output.contains("\x1b[32;1m"));
    }

    #[test]
    fn test_strip_color() {
        let input = format!("{}Hello {}World{}", RED, GREEN, RESET);
        let stripped = strip_color(&input);
        assert_eq!(stripped, "Hello World");
    }

    #[test]
    fn test_chat_color_for_team() {
        assert_eq!(chat_color_for(TeamColor::Red), RED);
        assert_eq!(chat_color_for(TeamColor::Strikethrough), "");
    }

    #[test]
    fn test_color_display_order() {
        assert_eq!(color_display_order(0), BLACK);
        assert_eq!(color_display_order(12), RED);
    }
}
