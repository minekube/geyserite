//! Chat decoration for chat type formatting
//!
//! Ported from: org/geysermc/geyser/text/ChatDecoration.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/text/ChatDecoration.java

use crate::session::cache::registry::RegistryEntryContext;
use nbtx::Value as NbtValue;
use std::collections::HashMap;

/// Represents text styling (color and decorations)
///
/// Simplified version of Kyori Adventure's Style class.
/// Contains color and formatting decorations.
#[derive(Debug, Clone, Default)]
pub struct Style {
    /// Text color (named or hex)
    pub color: Option<TextColor>,
    /// Bold formatting
    pub bold: Option<bool>,
    /// Italic formatting
    pub italic: Option<bool>,
    /// Underlined formatting
    pub underlined: Option<bool>,
    /// Strikethrough formatting
    pub strikethrough: Option<bool>,
    /// Obfuscated (magic) formatting
    pub obfuscated: Option<bool>,
}

impl Style {
    /// Create a new empty style
    pub fn new() -> Self {
        Self::default()
    }

    /// Create a style builder
    pub fn builder() -> StyleBuilder {
        StyleBuilder::default()
    }

    /// Merge another style into this one (other overrides self)
    pub fn merge(&self, other: &Style) -> Style {
        Style {
            color: other.color.clone().or_else(|| self.color.clone()),
            bold: other.bold.or(self.bold),
            italic: other.italic.or(self.italic),
            underlined: other.underlined.or(self.underlined),
            strikethrough: other.strikethrough.or(self.strikethrough),
            obfuscated: other.obfuscated.or(self.obfuscated),
        }
    }
}

/// Builder for Style
#[derive(Debug, Clone, Default)]
pub struct StyleBuilder {
    style: Style,
}

impl StyleBuilder {
    /// Set the color
    pub fn color(mut self, color: TextColor) -> Self {
        self.style.color = Some(color);
        self
    }

    /// Set a decoration
    pub fn decoration(mut self, decoration: TextDecoration, value: bool) -> Self {
        match decoration {
            TextDecoration::Bold => self.style.bold = Some(value),
            TextDecoration::Italic => self.style.italic = Some(value),
            TextDecoration::Underlined => self.style.underlined = Some(value),
            TextDecoration::Strikethrough => self.style.strikethrough = Some(value),
            TextDecoration::Obfuscated => self.style.obfuscated = Some(value),
        }
        self
    }

    /// Build the style
    pub fn build(self) -> Style {
        self.style
    }
}

/// Text decoration types
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextDecoration {
    Bold,
    Italic,
    Underlined,
    Strikethrough,
    Obfuscated,
}

/// Text color (named or hex)
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextColor {
    Named(NamedTextColor),
    Hex(String),
}

impl TextColor {
    /// Hex prefix for color strings
    pub const HEX_PREFIX: &'static str = "#";

    /// Create from hex string (e.g., "#FF0000")
    pub fn from_hex_string(hex: &str) -> Option<Self> {
        if hex.starts_with(Self::HEX_PREFIX) && hex.len() == 7 {
            Some(TextColor::Hex(hex.to_string()))
        } else {
            None
        }
    }
}

/// Named text colors (Minecraft's 16 named colors)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NamedTextColor {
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
}

impl NamedTextColor {
    /// Get named color from string
    pub fn from_name(name: &str) -> Option<Self> {
        match name.to_lowercase().as_str() {
            "black" => Some(NamedTextColor::Black),
            "dark_blue" => Some(NamedTextColor::DarkBlue),
            "dark_green" => Some(NamedTextColor::DarkGreen),
            "dark_aqua" => Some(NamedTextColor::DarkAqua),
            "dark_red" => Some(NamedTextColor::DarkRed),
            "dark_purple" => Some(NamedTextColor::DarkPurple),
            "gold" => Some(NamedTextColor::Gold),
            "gray" => Some(NamedTextColor::Gray),
            "dark_gray" => Some(NamedTextColor::DarkGray),
            "blue" => Some(NamedTextColor::Blue),
            "green" => Some(NamedTextColor::Green),
            "aqua" => Some(NamedTextColor::Aqua),
            "red" => Some(NamedTextColor::Red),
            "light_purple" => Some(NamedTextColor::LightPurple),
            "yellow" => Some(NamedTextColor::Yellow),
            "white" => Some(NamedTextColor::White),
            _ => None,
        }
    }
}

/// Chat decoration for formatting chat messages
///
/// Implements ChatTypeDecoration with translation key, parameters, and deserialized style.
#[derive(Debug, Clone)]
pub struct ChatDecoration {
    /// The translation key for this decoration
    translation_key: String,

    /// The parameters for the translation
    parameters: Vec<ChatParameter>,

    /// The deserialized style
    deserialized_style: Style,
}

impl ChatDecoration {
    /// Creates a new chat decoration
    ///
    /// # Arguments
    /// * `translation_key` - The translation key
    /// * `parameters` - The parameters
    /// * `deserialized_style` - The deserialized style
    pub fn new(
        translation_key: String,
        parameters: Vec<ChatParameter>,
        deserialized_style: Style,
    ) -> Self {
        Self {
            translation_key,
            parameters,
            deserialized_style,
        }
    }

    /// Gets the translation key
    pub fn translation_key(&self) -> &str {
        &self.translation_key
    }

    /// Gets the parameters
    pub fn parameters(&self) -> &[ChatParameter] {
        &self.parameters
    }

    /// Gets the deserialized style
    pub fn deserialized_style(&self) -> &Style {
        &self.deserialized_style
    }

    /// Reads a chat type from registry entry context
    ///
    /// Note: The ID is NOT ALWAYS THE SAME! ViaVersion as of 1.19 adds two registry
    /// entries that do NOT match vanilla. (This note has been passed around through
    /// several classes and iterations. It stays as a warning to anyone that dares to
    /// try and hardcode registry IDs.)
    ///
    /// # Arguments
    /// * `context` - The registry entry context
    ///
    /// # Returns
    /// The chat type
    pub fn read_chat_type(context: &RegistryEntryContext) -> ChatType {
        let tag = context.data();

        // Get the chat compound from the NBT data
        if let Some(chat) = get_compound_from_value(tag, "chat") {
            let translation_key = get_string(chat, "translation_key").unwrap_or_default();

            let style_tag = get_compound_from_map(chat, "style");
            let style = get_style_from_nbt(style_tag);

            let mut parameters = Vec::new();
            if let Some(parameters_list) = get_list(chat, "parameters") {
                for parameter in parameters_list {
                    if let NbtValue::String(param_str) = parameter {
                        parameters.push(ChatParameter::from_string(param_str.as_str()));
                    }
                }
            }

            return ChatType::new(Some(ChatDecoration::new(
                translation_key,
                parameters,
                style,
            )));
        }

        ChatType::new(None)
    }

    /// Gets the style from a chat type decoration
    ///
    /// If the decoration is our ChatDecoration type, returns the pre-deserialized style.
    /// Otherwise, deserializes from the raw NBT style data.
    ///
    /// # Arguments
    /// * `decoration` - The decoration (either ChatDecoration or raw protocol type)
    ///
    /// # Returns
    /// The style
    pub fn get_style_from_decoration(decoration: &ChatDecoration) -> Style {
        decoration.deserialized_style().clone()
    }
}

/// Chat parameter enumeration
///
/// Represents the different format parameters that can appear in chat type translation strings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatParameter {
    Sender,
    Content,
    Target,
    TeamName,
}

impl ChatParameter {
    /// Parse a chat parameter from string
    fn from_string(s: &str) -> Self {
        match s.to_uppercase().as_str() {
            "SENDER" => ChatParameter::Sender,
            "CONTENT" => ChatParameter::Content,
            "TARGET" => ChatParameter::Target,
            "TEAM_NAME" => ChatParameter::TeamName,
            _ => ChatParameter::Content,
        }
    }
}

/// Chat type containing optional decoration
///
/// Represents a registered chat type that defines how messages are formatted.
pub struct ChatType {
    decoration: Option<ChatDecoration>,
}

impl ChatType {
    /// Create a new chat type
    pub fn new(decoration: Option<ChatDecoration>) -> Self {
        Self { decoration }
    }

    /// Get the chat decoration
    pub fn decoration(&self) -> Option<&ChatDecoration> {
        self.decoration.as_ref()
    }
}

// ============================================================================
// NBT Helper Functions
// ============================================================================

/// Get a compound (map) from an NBT value by key
fn get_compound_from_value<'a>(value: &'a NbtValue, key: &str) -> Option<&'a HashMap<String, NbtValue>> {
    if let NbtValue::Compound(map) = value {
        if let Some(NbtValue::Compound(inner)) = map.get(key) {
            return Some(inner);
        }
    }
    None
}

/// Get a nested compound (map) from an existing compound by key
fn get_compound_from_map<'a>(map: &'a HashMap<String, NbtValue>, key: &str) -> Option<&'a HashMap<String, NbtValue>> {
    if let Some(NbtValue::Compound(inner)) = map.get(key) {
        return Some(inner);
    }
    None
}

/// Get a string from an NBT compound by key
fn get_string(map: &HashMap<String, NbtValue>, key: &str) -> Option<String> {
    if let Some(NbtValue::String(s)) = map.get(key) {
        Some(s.clone())
    } else {
        None
    }
}

/// Get a list from an NBT compound by key
fn get_list<'a>(map: &'a HashMap<String, NbtValue>, key: &str) -> Option<&'a Vec<NbtValue>> {
    if let Some(NbtValue::List(list)) = map.get(key) {
        Some(list)
    } else {
        None
    }
}

/// Get a boolean from an NBT compound by key
fn get_bool(map: &HashMap<String, NbtValue>, key: &str) -> Option<bool> {
    match map.get(key) {
        Some(NbtValue::Byte(b)) => Some(*b != 0),
        Some(NbtValue::Int(i)) => Some(*i != 0),
        Some(NbtValue::Long(l)) => Some(*l != 0),
        _ => None,
    }
}

/// Extract Style from an NBT map
///
/// Ported from: MessageTranslator.getStyleFromNbtMap(NbtMap)
///
/// Parses color and text decorations from NBT format.
pub fn get_style_from_nbt(map: Option<&HashMap<String, NbtValue>>) -> Style {
    let Some(map) = map else {
        return Style::default();
    };

    let mut builder = Style::builder();

    // Parse color
    if let Some(color_string) = get_string(map, "color") {
        if color_string.starts_with(TextColor::HEX_PREFIX) {
            if let Some(hex_color) = TextColor::from_hex_string(&color_string) {
                builder = builder.color(hex_color);
            }
        } else if let Some(named) = NamedTextColor::from_name(&color_string) {
            builder = builder.color(TextColor::Named(named));
        }
    }

    // Parse decorations
    if let Some(bold) = get_bool(map, "bold") {
        builder = builder.decoration(TextDecoration::Bold, bold);
    }
    if let Some(italic) = get_bool(map, "italic") {
        builder = builder.decoration(TextDecoration::Italic, italic);
    }
    if let Some(underlined) = get_bool(map, "underlined") {
        builder = builder.decoration(TextDecoration::Underlined, underlined);
    }
    if let Some(strikethrough) = get_bool(map, "strikethrough") {
        builder = builder.decoration(TextDecoration::Strikethrough, strikethrough);
    }
    if let Some(obfuscated) = get_bool(map, "obfuscated") {
        builder = builder.decoration(TextDecoration::Obfuscated, obfuscated);
    }

    builder.build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_named_text_color_from_name() {
        assert_eq!(NamedTextColor::from_name("red"), Some(NamedTextColor::Red));
        assert_eq!(NamedTextColor::from_name("RED"), Some(NamedTextColor::Red));
        assert_eq!(NamedTextColor::from_name("dark_blue"), Some(NamedTextColor::DarkBlue));
        assert_eq!(NamedTextColor::from_name("unknown"), None);
    }

    #[test]
    fn test_text_color_from_hex() {
        assert_eq!(
            TextColor::from_hex_string("#FF0000"),
            Some(TextColor::Hex("#FF0000".to_string()))
        );
        assert_eq!(TextColor::from_hex_string("FF0000"), None); // Missing #
        assert_eq!(TextColor::from_hex_string("#FFF"), None); // Too short
    }

    #[test]
    fn test_chat_parameter_from_string() {
        assert_eq!(ChatParameter::from_string("SENDER"), ChatParameter::Sender);
        assert_eq!(ChatParameter::from_string("sender"), ChatParameter::Sender);
        assert_eq!(ChatParameter::from_string("CONTENT"), ChatParameter::Content);
        assert_eq!(ChatParameter::from_string("unknown"), ChatParameter::Content);
    }

    #[test]
    fn test_style_merge() {
        let base = Style {
            color: Some(TextColor::Named(NamedTextColor::Red)),
            bold: Some(true),
            italic: None,
            underlined: None,
            strikethrough: None,
            obfuscated: None,
        };
        let other = Style {
            color: Some(TextColor::Named(NamedTextColor::Blue)),
            bold: None,
            italic: Some(true),
            underlined: None,
            strikethrough: None,
            obfuscated: None,
        };

        let merged = base.merge(&other);
        assert_eq!(merged.color, Some(TextColor::Named(NamedTextColor::Blue))); // Overridden
        assert_eq!(merged.bold, Some(true)); // Kept from base
        assert_eq!(merged.italic, Some(true)); // Added from other
    }

    #[test]
    fn test_get_style_from_nbt() {
        let mut map = HashMap::new();
        map.insert("color".to_string(), NbtValue::String("red".to_string()));
        map.insert("bold".to_string(), NbtValue::Byte(1));
        map.insert("italic".to_string(), NbtValue::Byte(0));

        let style = get_style_from_nbt(Some(&map));

        assert_eq!(style.color, Some(TextColor::Named(NamedTextColor::Red)));
        assert_eq!(style.bold, Some(true));
        assert_eq!(style.italic, Some(false));
        assert_eq!(style.underlined, None);
    }

    #[test]
    fn test_get_style_from_nbt_hex_color() {
        let mut map = HashMap::new();
        map.insert("color".to_string(), NbtValue::String("#FF5500".to_string()));

        let style = get_style_from_nbt(Some(&map));

        assert_eq!(style.color, Some(TextColor::Hex("#FF5500".to_string())));
    }

    #[test]
    fn test_get_style_from_nbt_empty() {
        let style = get_style_from_nbt(None);
        assert!(style.color.is_none());
        assert!(style.bold.is_none());
    }
}
