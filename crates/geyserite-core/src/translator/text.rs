//! Message translation utilities
//!
//! Ported from: org/geysermc/geyser/translator/text/MessageTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/text/MessageTranslator.java
//!
//! Provides utilities for translating and processing chat messages
//! between Bedrock and Java Edition formats.

use bedrock_protocol_rs::packet::{TextPacket, TextType};
use geyserite_protocol_java::packets::ChatTypeHolder;
use serde_json::{json, Map, Value};
use uuid::Uuid;

use crate::session::cache::{chat_style, ChatDecoration, ChatDecorationParameter};
use crate::session::GeyserSession;
use crate::text::{GeyserLocale, MinecraftLocale};
use crate::translator::component;
use crate::util::nbt_map::{Compound, NbtMapExt};

/// Minecraft color code escape character (section sign)
pub const COLOR_ESCAPE: char = '\u{00A7}';

/// Maximum message length allowed
pub const MAX_MESSAGE_LENGTH: usize = 256;

/// Reset format code
pub const RESET: &str = "\u{00A7}r";

/// Converts a Java message to Bedrock's legacy format, with a leading reset: in some places
/// Bedrock has built-in colors.
///
/// The message is a component in JSON, anything else is plain text.
///
/// Ported from: `MessageTranslator.convertMessage(Component, String)`
pub fn convert_message(message: &str, locale: &str) -> String {
    component::to_bedrock(&parse_component(message), locale, true)
}

/// Converts a Java message like [`convert_message`], but without the leading reset.
///
/// Ported from: `MessageTranslator.convertMessageRaw(Component, String)`
pub fn convert_message_raw(message: &str, locale: &str) -> String {
    component::to_bedrock(&parse_component(message), locale, false)
}

/// Converts a component in NBT like [`convert_message_raw`].
///
/// Ported from: `MessageTranslator.signTextFromNbtTag`
pub fn convert_nbt_tag_raw(tag: &nbtx::Value, locale: &str) -> String {
    component::to_bedrock(&component_from_nbt(tag, &Map::new()), locale, false)
}

/// Converts a component in NBT to JSON. Unlike in packets the first one of a list isn't the parent
/// of the others, and arguments keep the style around their translation.
///
/// Ported from: `MessageTranslator.componentFromNbtTag(Object, Style)`
fn component_from_nbt(tag: &nbtx::Value, style: &Map<String, Value>) -> Value {
    let list = |list: &[nbtx::Value], style: &Map<String, Value>| -> Vec<Value> {
        list.iter().map(|tag| component_from_nbt(tag, style)).collect()
    };
    let map = match tag {
        nbtx::Value::String(text) => return text.as_str().into(),
        nbtx::Value::List(tags) => return json!({ "text": "", "extra": list(tags, style) }),
        nbtx::Value::Compound(map) => map,
        _ => &Default::default(),
    };

    let mut component = style_from_nbt(map);
    let mut inherited = style.clone();
    inherited.extend(component.clone());

    let string = |key| map.string_or_none(key);
    if let Some(text) = string("text").or_else(|| string("")) {
        component.insert("text".into(), text.into());
    } else if let Some(key) = string("translate") {
        component.insert("translate".into(), key.into());
        if let Some(fallback) = string("fallback") {
            component.insert("fallback".into(), fallback.into());
        }
        let arguments = match map.get("with") {
            Some(nbtx::Value::List(arguments)) => list(arguments, style),
            Some(argument) => vec![component_from_nbt(argument, style)],
            None => vec![],
        };
        let styled = arguments.into_iter().map(|argument| -> Value {
            let mut component = style.clone();
            match argument {
                Value::Object(argument) => component.extend(argument),
                text => drop(component.insert("text".into(), text)),
            }
            component.into()
        });
        component.insert("with".into(), Value::Array(styled.collect()));
    } else {
        tracing::error!("Expected a text, a list of components, or a component with a text or translate key");
        return "".into();
    }
    if let Some(extra) = map.get("extra") {
        component.insert("extra".into(), vec![component_from_nbt(extra, &inherited)].into());
    }
    component.into()
}

/// The style of a component. It is copied to everything in the component, so only what Java
/// understands gets into it.
///
/// Ported from: `MessageTranslator.getStyleFromNbtMap(NbtMap)`
fn style_from_nbt(map: &Compound) -> Map<String, Value> {
    let mut style = Map::new();
    if let Some(name) = map.string_or_none("color") {
        if let Some((r, g, b)) = parse_hex_color(name) {
            style.insert("color".into(), format!("#{r:02x}{g:02x}{b:02x}").into());
        } else if is_named_color(name) {
            style.insert("color".into(), name.into());
        }
    }
    for key in ["bold", "italic", "underlined", "strikethrough", "obfuscated"] {
        if let Some(nbtx::Value::Byte(value)) = map.get(key) {
            style.insert(key.into(), (*value != 0).into());
        }
    }
    style
}

/// Converts a Java message to its text, without any formats.
///
/// Ported from: `MessageTranslator.convertToPlainText(Component, String)`
pub fn convert_component_to_plain_text(message: &str, locale: &str) -> String {
    component::to_plain_text(&parse_component(message), locale)
}

/// Parses a component. A text that isn't JSON is the text of the component: components that are
/// just a string in NBT arrive here without quotes.
pub(crate) fn parse_component(message: &str) -> serde_json::Value {
    let parsed = if message.starts_with(['{', '[', '"']) { serde_json::from_str(message).ok() } else { None };
    parsed.unwrap_or_else(|| message.into())
}

/// The full set of legacy formatting characters and their RGB values that Java's
/// `MessageTranslator` registers on its Bedrock `LegacyComponentSerializer`, in the exact
/// order they're added there (this order matters: `TextColor.nearestColorTo` walks the list
/// in order and keeps the first strictly-closer match, so ties break on list position).
///
/// The first 16 are the standard `NamedTextColor`s (`CharacterAndFormat.defaults()`), taken
/// from `net.kyori.adventure.text.format.NamedTextColor`. The rest are Bedrock's
/// material-themed colors, added on top in
/// `org.geysermc.geyser.translator.text.MessageTranslator`'s static initializer (Minecoin Gold
/// through Resin, added in GeyserMC/Geyser@083fc990f "Add resin color in MessageTranslator
/// (#6153)"). Bedrock's legacy formatting codes `m` (strikethrough) and `n` (underlined) are
/// removed from the decoration set there (MCPE-41729 - Bedrock doesn't support them) and their
/// characters reused for Redstone and Copper.
///
/// Ported from: `MessageTranslator`'s static initializer (`formats` list) in
/// org/geysermc/geyser/translator/text/MessageTranslator.java
const COLOR_PALETTE: &[(char, u8, u8, u8)] = &[
    ('0', 0x00, 0x00, 0x00), // black
    ('1', 0x00, 0x00, 0xaa), // dark_blue
    ('2', 0x00, 0xaa, 0x00), // dark_green
    ('3', 0x00, 0xaa, 0xaa), // dark_aqua
    ('4', 0xaa, 0x00, 0x00), // dark_red
    ('5', 0xaa, 0x00, 0xaa), // dark_purple
    ('6', 0xff, 0xaa, 0x00), // gold
    ('7', 0xaa, 0xaa, 0xaa), // gray
    ('8', 0x55, 0x55, 0x55), // dark_gray
    ('9', 0x55, 0x55, 0xff), // blue
    ('a', 0x55, 0xff, 0x55), // green
    ('b', 0x55, 0xff, 0xff), // aqua
    ('c', 0xff, 0x55, 0x55), // red
    ('d', 0xff, 0x55, 0xff), // light_purple
    ('e', 0xff, 0xff, 0x55), // yellow
    ('f', 0xff, 0xff, 0xff), // white
    ('g', 221, 214, 5),      // Minecoin Gold
    ('h', 227, 212, 209),    // Quartz
    ('i', 206, 202, 202),    // Iron
    ('j', 68, 58, 59),       // Netherite
    ('m', 151, 22, 7),       // Redstone
    ('n', 180, 104, 77),     // Copper
    ('p', 222, 177, 45),     // Gold (material)
    ('q', 17, 160, 54),      // Emerald
    ('s', 44, 186, 168),     // Diamond
    ('t', 33, 73, 123),      // Lapis
    ('u', 154, 92, 198),     // Amethyst
    ('v', 235, 114, 20),     // Resin
];

/// Convert RGB (0-255 each) to (hue, saturation, value), all normalized to `0.0..=1.0`.
///
/// Ported from: `net.kyori.adventure.util.HSVLike.fromRGB(int, int, int)`
fn rgb_to_hsv(r: u8, g: u8, b: u8) -> (f32, f32, f32) {
    let rf = r as f32 / 255.0;
    let gf = g as f32 / 255.0;
    let bf = b as f32 / 255.0;

    let min = rf.min(gf).min(bf);
    let max = rf.max(gf).max(bf);
    let delta = max - min;

    let s = if max != 0.0 { delta / max } else { 0.0 };
    if s == 0.0 {
        return (0.0, s, max);
    }

    let mut h = if rf == max {
        (gf - bf) / delta
    } else if gf == max {
        2.0 + (bf - rf) / delta
    } else {
        4.0 + (rf - gf) / delta
    };
    h *= 60.0;
    if h < 0.0 {
        h += 360.0;
    }

    (h / 360.0, s, max)
}

/// Distance metric between two HSV colors, weighting hue more heavily than saturation/value.
///
/// This value is unitless and should only be used to compare with other colors.
///
/// Ported from: `net.kyori.adventure.text.format.TextColorImpl.distance(HSVLike, HSVLike)`
fn hsv_distance(a: (f32, f32, f32), b: (f32, f32, f32)) -> f32 {
    let (h1, s1, v1) = a;
    let (h2, s2, v2) = b;
    let hue_distance = 3.0 * (h1 - h2).abs().min(1.0 - (h1 - h2).abs());
    let saturation_diff = s1 - s2;
    let value_diff = v1 - v2;
    hue_distance * hue_distance + saturation_diff * saturation_diff + value_diff * value_diff
}

/// Find the legacy formatting character in [`COLOR_PALETTE`] nearest to the given RGB color.
///
/// Ported from: `net.kyori.adventure.text.format.TextColor.nearestColorTo(List, TextColor)`,
/// as invoked by `LegacyComponentSerializerImpl.toLegacyCode(TextFormat)` when hex colors are
/// disabled (which is the case for Bedrock, via `LegacyComponentSerializer.legacySection()`).
fn nearest_palette_char(r: u8, g: u8, b: u8) -> char {
    let target = rgb_to_hsv(r, g, b);

    let mut matched = COLOR_PALETTE[0].0;
    let mut matched_distance = f32::MAX;
    for &(ch, pr, pg, pb) in COLOR_PALETTE {
        let distance = hsv_distance(target, rgb_to_hsv(pr, pg, pb));
        if distance < matched_distance {
            matched = ch;
            matched_distance = distance;
        }
        if distance == 0.0 {
            // Same colour! whoo!
            break;
        }
    }
    matched
}

/// The value of a color like `#RRGGBB`
///
/// Ported from: `net.kyori.adventure.text.format.TextColor.fromHexString(String)`
fn parse_hex_color(color: &str) -> Option<(u8, u8, u8)> {
    let value = i32::from_str_radix(color.strip_prefix('#')?, 16).ok()?;
    let [_, r, g, b] = value.to_be_bytes();
    Some((r, g, b))
}

const COLOR_NAMES: [&str; 16] = [
    "black", "dark_blue", "dark_green", "dark_aqua", "dark_red", "dark_purple", "gold", "gray",
    "dark_gray", "blue", "green", "aqua", "red", "light_purple", "yellow", "white",
];

/// The code of a color in Bedrock's legacy format. An RGB color becomes the nearest one of
/// [`COLOR_PALETTE`], since Bedrock has no RGB texts.
///
/// Ported from: `LegacyComponentSerializerImpl.toLegacyCode(TextFormat)`
pub(crate) fn color_to_code(color: &str) -> Option<char> {
    if let Some((r, g, b)) = parse_hex_color(color) {
        return Some(nearest_palette_char(r, g, b));
    }
    let index = COLOR_NAMES.iter().position(|name| *name == color)?;
    Some(COLOR_PALETTE[index].0)
}

/// Whether a color is one of Java's 16 named colors, also if it's written as RGB
///
/// Ported from: `net.kyori.adventure.text.format.TextColor.color(int)`
pub(crate) fn is_named_color(color: &str) -> bool {
    match parse_hex_color(color) {
        Some(rgb) => COLOR_PALETTE[..COLOR_NAMES.len()].iter().any(|(_, r, g, b)| (*r, *g, *b) == rgb),
        None => COLOR_NAMES.contains(&color),
    }
}

/// Converts a Java message like [`convert_message`] for item tooltips, where it's gray.
///
/// Ported from: `MessageTranslator.convertMessageForTooltip(Component, String)`
pub fn convert_message_for_tooltip(message: &str, locale: &str) -> String {
    format!("{RESET}{}{}", crate::text::chat_color::GRAY, convert_message_raw(message, locale))
}

/// Converts a Java message that is either a component in JSON or a text in the legacy format.
///
/// Ported from: `MessageTranslator.convertMessageLenient(String, String)`
pub fn convert_message_lenient(message: &str, locale: &str) -> String {
    if message.trim().is_empty() {
        return message.to_string();
    }
    if let Ok(component) = serde_json::from_str(message) {
        return component::to_bedrock(&component, locale, true);
    }
    // Gson also reads a single word without quotes as a text
    let is_word = !message.contains(|c: char| c.is_whitespace() || "/\\;#=[]{}:,'\"".contains(c));
    let converted = if is_word {
        component::to_bedrock(&message.into(), locale, true)
    } else {
        component::legacy_to_bedrock(message, true)
    };
    // An empty message loses its reset
    if message.starts_with(RESET) && !converted.starts_with(RESET) {
        return format!("{RESET}{converted}");
    }
    converted
}

/// The text of a message that is either a component in JSON or a text in the legacy format.
///
/// Ported from: `MessageTranslator.convertToPlainTextLenient(String, String)`
pub fn convert_to_plain_text_lenient(message: &str, locale: &str) -> String {
    let is_object = message.starts_with('{') && message.ends_with('}');
    let component = if is_object { serde_json::from_str(message).ok() } else { None };
    match component {
        Some(component) => component::to_plain_text(&component, locale),
        None => component::legacy_to_plain_text(message),
    }
}

/// Whether a component is equal to `Component.empty()`: a text without content, style and children
pub(crate) fn is_empty_component(message: &str) -> bool {
    match parse_component(message) {
        Value::String(text) => text.is_empty(),
        Value::Object(component) => {
            component.len() == 1 && component.get("text").is_some_and(|text| text == "")
        }
        _ => false,
    }
}

/// Shows a chat message with the decoration of its chat type.
///
/// All of the texts are components in JSON.
///
/// Ported from: `MessageTranslator.handleChatPacket`
pub fn handle_chat_packet(
    session: &GeyserSession,
    message: &str,
    chat_type: &ChatTypeHolder,
    target_name: Option<&str>,
    sender_name: &str,
    sender: Option<Uuid>,
) {
    let xuid = match sender {
        None => session.xuid().unwrap_or_default(),
        Some(sender) => {
            // Prefer looking up xuid using the session to catch linked players
            let player = crate::geyser::Geyser::try_instance()
                .and_then(|geyser| geyser.session_manager().get_session(&sender));
            match player {
                Some(player) => player.xuid().unwrap_or_default(),
                None if sender.get_version_num() == 0 => (sender.as_u128() as i64).to_string(),
                None => String::new(),
            }
        }
    };
    let component = match chat_type {
        ChatTypeHolder::Id(id) => {
            let registries = session.registry_cache().read();
            registries
                .chat_type_by_id(*id)
                .map(|chat_type| chat_type.chat.decorate(message, sender_name, target_name))
        }
        ChatTypeHolder::Custom(chat_type) => {
            let chat = &chat_type.chat;
            let parameters = chat.parameters.iter();
            let decoration = ChatDecoration {
                translation_key: chat.translation_key.clone(),
                parameters: parameters
                    .filter_map(|name| ChatDecorationParameter::from_str(name))
                    .collect(),
                style: chat_style(&chat.style),
            };
            Some(decoration.decorate(message, sender_name, target_name))
        }
    };
    if component.is_none() {
        tracing::debug!("Likely illegal chat type detection found.");
    }
    // As of 1.19 - do this to apply all the styling for signed messages
    // Though, Bedrock cannot care about the signed stuff.
    let message = convert_message(component.as_deref().unwrap_or(message), &session.locale());
    log_chat_send(message.len());

    session.send_packet(&TextPacket {
        text_type: TextType::Chat,
        message,
        xuid,
        ..Default::default()
    });
}

/// Chat content may include names, addresses, or arbitrary player text; never preview it.
pub(crate) fn log_chat_send(message_len: usize) {
    tracing::debug!("Sending chat to Bedrock (message_len={message_len}, content=redacted)");
}

/// Get a translation for a translation key
///
/// Returns the translated string for the given key and locale.
/// If no translation is found, returns the key itself.
///
/// This is used for simple translation lookups where no argument
/// substitution is needed (the caller handles that separately).
pub fn get_translation(key: &str, locale: &str) -> String {
    MinecraftLocale::get_locale_string_if_present(key, locale).unwrap_or_else(|| {
        // Common chat type translations (fallbacks for when locale isn't loaded)
        match key {
            "chat.type.text" => "<%s> %s".to_string(),
            "chat.type.announcement" => "[%s] %s".to_string(),
            "chat.type.emote" => "* %s %s".to_string(),
            "chat.type.team.text" => "<%s> [%s] %s".to_string(),
            "chat.type.team.sent" => "-> %s: %s".to_string(),
            "commands.message.display.incoming" => "%s whispers to you: %s".to_string(),
            "commands.message.display.outgoing" => "You whisper to %s: %s".to_string(),
            _ => key.to_string(),
        }
    })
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

/// Convert a message coming *from* a Bedrock client to plain text.
///
/// Same stripping behavior as [`convert_to_plain_text`], but gated by the
/// `gameplay.block-legacy-codes` config option: when that option is disabled,
/// legacy formatting codes typed by Bedrock players are passed through unchanged
/// instead of being stripped. Unlike on Java Edition, typing section signs for
/// legacy color codes is possible on Bedrock Edition.
///
/// Ported from: `MessageTranslator.convertIncomingToPlainText(String)` added in
/// GeyserMC/Geyser@850d4deed. If Geyser hasn't been initialized yet (e.g. in
/// tests), this matches Java's `instance == null` fallback and strips codes.
pub fn convert_incoming_to_plain_text(message: &str) -> String {
    let block_legacy_codes = crate::geyser::Geyser::try_instance()
        .map(|geyser| geyser.config().gameplay.block_legacy_codes)
        .unwrap_or(true);

    if block_legacy_codes {
        convert_to_plain_text(message)
    } else {
        message.to_string()
    }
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

/// Whether a message is longer than Java allows, which the player is told.
///
/// Ported from: `MessageTranslator.isTooLong(String, GeyserSession)`
pub fn is_too_long(message: &str, session: &GeyserSession) -> bool {
    let length = message.encode_utf16().count();
    if length <= MAX_MESSAGE_LENGTH {
        return false;
    }
    let length = length.to_string();
    let text = GeyserLocale::get_player_locale_string("geyser.chat.too_long", &session.locale(), &[&length]);
    session.send_message(&text);
    true
}

/// Message translator namespace for static methods
pub struct MessageTranslator;

impl MessageTranslator {
    /// Deserialize an NbtMap with a description text component (usually provided from a registry)
    /// into a Bedrock-formatted string.
    ///
    /// Ported from: MessageTranslator.deserializeDescription(GeyserSession, NbtMap)
    pub fn deserialize_description(session: &GeyserSession, tag: &nbtx::Value) -> String {
        let description = match tag {
            nbtx::Value::Compound(map) => map.get("description"),
            _ => None,
        };
        Self::convert_from_nullable_nbt_tag(session, description).unwrap_or_default()
    }

    /// Convert an optional NBT text component tag to a Bedrock-formatted string.
    ///
    /// Ported from: MessageTranslator.convertFromNullableNbtTag(Optional<GeyserSession>, Object)
    pub fn convert_from_nullable_nbt_tag(session: &GeyserSession, tag: Option<&nbtx::Value>) -> Option<String> {
        let component = component_from_nbt(tag?, &Map::new());
        Some(component::to_bedrock(&component, &session.locale(), true))
    }

    /// Convert an NBT value to a JSON value for component parsing
    pub(crate) fn nbt_to_json(value: &nbtx::Value) -> Option<Value> {
        match value {
            nbtx::Value::String(s) => Some(Value::String(s.clone())),
            nbtx::Value::Byte(b) => Some(Value::Number((*b as i64).into())),
            nbtx::Value::Short(s) => Some(Value::Number((*s as i64).into())),
            nbtx::Value::Int(i) => Some(Value::Number((*i as i64).into())),
            nbtx::Value::Long(l) => Some(Value::Number((*l).into())),
            nbtx::Value::Float(f) => serde_json::Number::from_f64(*f as f64)
                .map(Value::Number),
            nbtx::Value::Double(d) => serde_json::Number::from_f64(*d)
                .map(Value::Number),
            nbtx::Value::Compound(map) => {
                let mut obj = Map::new();
                for (key, val) in map {
                    if let Some(json_val) = Self::nbt_to_json(val) {
                        obj.insert(key.clone(), json_val);
                    }
                }
                Some(Value::Object(obj))
            }
            nbtx::Value::List(list) => {
                let arr: Vec<Value> = list
                    .iter()
                    .filter_map(Self::nbt_to_json)
                    .collect();
                Some(Value::Array(arr))
            }
            nbtx::Value::ByteArray(arr) => {
                let values: Vec<Value> = arr.iter()
                    .map(|b| Value::Number((*b as i64).into()))
                    .collect();
                Some(Value::Array(values))
            }
            nbtx::Value::IntArray(arr) => {
                let values: Vec<Value> = arr.iter()
                    .map(|i| Value::Number((*i as i64).into()))
                    .collect();
                Some(Value::Array(values))
            }
            nbtx::Value::LongArray(arr) => {
                let values: Vec<Value> = arr.iter()
                    .map(|l| Value::Number((*l).into()))
                    .collect();
                Some(Value::Array(values))
            }
        }
    }

    /// Convert a message to plain text by stripping formatting codes
    ///
    /// Delegates to the standalone `convert_to_plain_text` function.
    pub fn convert_to_plain_text(message: &str) -> String {
        convert_to_plain_text(message)
    }

    /// Convert a message coming from a Bedrock client to plain text.
    ///
    /// Delegates to the standalone `convert_incoming_to_plain_text` function.
    pub fn convert_incoming_to_plain_text(message: &str) -> String {
        convert_incoming_to_plain_text(message)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chat_types_decorate_the_message() {
        use ChatDecorationParameter::{Content, Sender, Target};
        let decorate = |key: &str, parameters: &[ChatDecorationParameter], style: &str| {
            let decoration = ChatDecoration {
                translation_key: key.to_string(),
                parameters: parameters.to_vec(),
                style: serde_json::from_str(style).unwrap(),
            };
            let name = r#"{"text":"Steve","color":"red"}"#;
            convert_message(&decoration.decorate(r#""waves""#, name, Some(r#""Red""#)), "en_us")
        };
        assert_eq!(decorate("* %s %s", &[Sender, Content], "{}"), "§r* §cSteve§r waves");
        let whisper = decorate("%s: %s", &[Sender, Content], r#"{"color":"gray","italic":true}"#);
        assert!(whisper.contains("§7§o"), "{whisper}");
        // The target always comes first
        let team = decorate("%s %s %s", &[Sender, Target, Content], "{}");
        assert!(team.starts_with("§rRed"), "{team}");
    }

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
    fn test_convert_incoming_to_plain_text_defaults_to_stripping() {
        // With no Geyser instance initialized (the common case for unit tests),
        // behavior must match Java's `instance == null` fallback: strip legacy codes.
        // (block-legacy-codes also defaults to `true` when a config is present.)
        assert_eq!(
            convert_incoming_to_plain_text("§aHello §bWorld"),
            "Hello World"
        );
        assert_eq!(convert_incoming_to_plain_text("No formatting"), "No formatting");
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

    #[test]
    fn test_convert_message_plain_text() {
        // Plain text should pass through unchanged
        assert_eq!(convert_message("Hello World", "en_US"), "§rHello World");
        assert_eq!(convert_message("", "en_US"), "");
    }

    #[test]
    fn test_convert_message_json_text_component() {
        // Simple text component
        assert_eq!(
            convert_message(r#"{"text":"Hello World"}"#, "en_US"),
            "§rHello World"
        );

        // Text component with color
        let result = convert_message(r#"{"text":"Red text","color":"red"}"#, "en_US");
        assert!(result.contains("Red text"));
        assert!(result.contains("§c")); // Red color code

        // Text with bold
        let result = convert_message(r#"{"text":"Bold","bold":true}"#, "en_US");
        assert!(result.contains("Bold"));
        assert!(result.contains("§l")); // Bold code
    }

    #[test]
    fn test_convert_message_bare_json_string_literal() {
        // Regression: `NbtComponentSerializer.tagComponentToJson` (MCProtocolLib) can
        // legitimately produce a bare JSON string (not wrapped in `{"text": ...}`) for a
        // component whose NBT root is a raw TAG_String - e.g. advancement titles/descriptions
        // decoded via `crate::data::read_nbt` + `NbtComponentSerializer::tag_component_to_json`
        // in geyserite-protocol-java. Before this fix, `convert_message` only attempted JSON
        // parsing when the message started with `{`/`[`, so a bare `"Hello"` literal fell
        // through to the plain-text branch and displayed with its quote characters intact.
        assert_eq!(convert_message(r#""Hello""#, "en_US"), "§rHello");
    }

    #[test]
    fn test_convert_message_json_translate() {
        // Translatable component with known key
        assert_eq!(
            convert_message(r#"{"translate":"disconnect.timeout"}"#, "en_US"),
            "§rConnection timed out"
        );

        // Translatable with fallback
        assert_eq!(
            convert_message(r#"{"translate":"unknown.key","fallback":"Fallback text"}"#, "en_US"),
            "§rFallback text"
        );

        // Unknown key without fallback returns key
        assert_eq!(
            convert_message(r#"{"translate":"some.unknown.key"}"#, "en_US"),
            "§rsome.unknown.key"
        );
    }

    #[test]
    fn test_convert_message_json_extra() {
        // Component with extra array
        assert_eq!(
            convert_message(r#"{"text":"Hello ","extra":[{"text":"World"}]}"#, "en_US"),
            "§rHello World"
        );

        // Nested extras
        assert_eq!(
            convert_message(r#"{"text":"A","extra":[{"text":"B","extra":[{"text":"C"}]}]}"#, "en_US"),
            "§rABC"
        );
    }

    #[test]
    fn test_convert_message_json_array() {
        // Array of components
        assert_eq!(
            convert_message(r#"[{"text":"Hello "},{"text":"World"}]"#, "en_US"),
            "§rHello World"
        );

        // Array with plain strings
        assert_eq!(
            convert_message(r#"["Hello"," ","World"]"#, "en_US"),
            "§rHello World"
        );
    }

    /// Ported from: `MessageTranslatorTest.convertMessage`
    #[test]
    #[rustfmt::skip]
    fn messages_are_converted_like_java() {
        for (json, expected) in [
            (
                r#"{"text":"","extra":[{"text":"DoctorMad9952 joined the game","color":"yellow"}]}"#,
                "§r§eDoctorMad9952 joined the game",
            ),
            (
                r#"{"text":"","extra":["Plugins (3): ",{"text":"WorldEdit","color":"green"},{"text":", ","color":"white"},{"text":"ViaVersion","color":"green"},{"text":", ","color":"white"},{"text":"Geyser-Spigot","color":"green"}]}"#,
                "§rPlugins (3): §aWorldEdit§r§f, §r§aViaVersion§r§f, §r§aGeyser-Spigot",
            ),
            (
                r##"{"extra":[{"text":"          "},{"color":"gold","text":"The "},{"color":"#E14248","obfuscated":true,"text":"||"},{"color":"#3AA9FF","bold":true,"text":"CubeCraft"},{"color":"#E14248","obfuscated":true,"text":"||"},{"color":"gold","text":" Network "},{"color":"green","text":"[1.8/1.9+]\n         "},{"color":"#f5e342","text":"✦ "},{"color":"#b042f5","bold":true,"text":"N"},{"color":"#c142f5","bold":true,"text":"E"},{"color":"#d342f5","bold":true,"text":"W"},{"color":"#e442f5","bold":true,"text":":"},{"color":"#f542f5","bold":true,"text":" "},{"color":"#bcf542","bold":true,"text":"A"},{"color":"#acee3f","bold":true,"text":"M"},{"color":"#9ce73c","bold":true,"text":"O"},{"color":"#8ce039","bold":true,"text":"N"},{"color":"#7cd936","bold":true,"text":"G"},{"color":"#6cd233","bold":true,"text":" "},{"color":"#5ccb30","bold":true,"text":"S"},{"color":"#4cc42d","bold":true,"text":"L"},{"color":"#3cbd2a","bold":true,"text":"I"},{"color":"#2cb627","bold":true,"text":"M"},{"color":"#1caf24","bold":true,"text":"E"},{"color":"#0ca821","bold":true,"text":"S"},{"color":"#f5e342","text":" "},{"color":"#6d7c87","text":"(kinda sus) "},{"color":"#f5e342","text":"✦"}],"text":""}"##,
                "§r          §6The §r§c§k||§r§b§lCubeCraft§r§c§k||§r§6 Network §r§a[1.8/1.9+]\n§a         §r§e✦ §r§d§lN§r§d§lE§r§d§lW§r§d§l:§r§d§l §r§e§lA§r§e§lM§r§e§lO§r§a§lN§r§a§lG§r§a§l §r§a§lS§r§2§lL§r§2§lI§r§q§lM§r§q§lE§r§q§lS§r§e §r§t(kinda sus) §r§e✦",
            ),
            (
                r##"{"text":"","extra":[{"text":"","extra":[{"text":"[","color":"gray"},{"text":"H","color":"yellow"},{"text":"]","color":"gray"},{"text":" ","color":"white"},{"text":"GUEST","color":"#b7b7b7","bold":true}]},{"text":"","extra":[{"text":" ","bold":true},{"text":"»","color":"blue"},{"text":" ","color":"gray"}]},{"text":"","extra":[{"text":"rtm516","color":"white"},{"text":": ","color":"gray"},{"text":"","color":"white"}]},{"text":"","extra":[{"text":"This is an amazing bedrock test message","color":"white"}]}]}"##,
                "§r§7[§r§eH§r§7]§r§f §r§7§lGUEST§r§l §r§9»§r§7 §r§frtm516§r§7: §r§fThis is an amazing bedrock test message",
            ),
            (
                r##"{"color":"#F7DC77","text":" Contribute to a weekly community goal.\n All participants will receive a reward\n and the top 3 will get extra bonus prizes!"}"##,
                "§r§e Contribute to a weekly community goal.\n§e All participants will receive a reward\n§e and the top 3 will get extra bonus prizes!",
            ),
            (
                r#"{"text":"","extra":[{"text":"§cContribute to a weekly community goal.\nAll ","color":"yellow"},{"text":"participants will receive a reward\nand ","color":"green"},{"text":"the top 3 will get extra bonus prizes!"}]}"#,
                "§r§e§r§cContribute to a weekly community goal.\n§cAll §r§aparticipants will receive a reward\n§aand §rthe top 3 will get extra bonus prizes!",
            ),
            (
                r#"{"translate":"tt{tt%stt}tt","with":["AA"]}"#,
                "§rtt{ttAAtt}tt",
            ),
            (
                r#"{"translate":"tt{'tt%stt'{tt","with":["AA"]}"#,
                "§rtt{'ttAAtt'{tt",
            ),
            (
                r#"{"translate":"tt{''{tt"}"#,
                "§rtt{''{tt",
            ),
            (
                r#"{"translate":"tt{{''}}tt"}"#,
                "§rtt{{''}}tt",
            ),
            (
                r#"{"text":"abc§r","color":"yellow"}"#,
                "§r§eabc",
            ),
            (
                r#"{"text":"abc§r§r","color":"yellow"}"#,
                "§r§eabc",
            ),
            (
                r#"{"text":"abc§rd","color":"yellow"}"#,
                "§r§eabc§rd",
            ),
            (
                r#"{"text":"abc§r§rd","color":"yellow"}"#,
                "§r§eabc§rd",
            ),
            (
                r#"{"text":"abc§rde","color":"yellow"}"#,
                "§r§eabc§rde",
            ),
            (
                r#"{"text":"abc§r§rde","color":"yellow"}"#,
                "§r§eabc§rde",
            ),
            (
                r#"{"text":"abc§","color":"yellow"}"#,
                "§r§eabc",
            ),
        ] {
            assert_eq!(convert_message(json, "en_US"), expected, "{json}");
        }
    }

    /// Ported from: `MessageTranslatorTest.convertMessageLenient`
    #[test]
    fn lenient_messages_are_converted_like_java() {
        for (message, expected) in [
            ("\n\n\n\n", "\n\n\n\n"),
            ("", ""),
            ("§r§eGame Selector", "§r§eGame Selector"),
            ("§m§nBold Underline", "§rBold Underline"),
            ("§r§r§d[Test]§r", "§r§d[Test]"),
        ] {
            assert_eq!(convert_message_lenient(message, "en_US"), expected, "{message}");
        }
    }

    /// Ported from: `MessageTranslatorTest.convertIncomingToPlainText`
    #[test]
    fn messages_are_converted_to_plain_text() {
        let colors = "§cM§6a§en§ay §bc§5o§cl§6o§er§as §bh§5e§cr§6e";
        assert_eq!(convert_incoming_to_plain_text(colors), "Many colors here");
        for (message, expected) in [
            (r#"{"extra":[{"color":"red","text":"Many "},{"color":"gold","text":"colors "}],"text":"","bold":true}"#, "Many colors "),
            (colors, "Many colors here"),
            ("§kObf §lBold §mStrikethrough §nUnderline §oItalic §rReset", "Obf Bold Strikethrough Underline Italic Reset"),
            ("§rStrange", "Strange"),
            ("", ""),
            ("     ", "     "),
        ] {
            assert_eq!(convert_to_plain_text_lenient(message, "en_US"), expected, "{message}");
        }
    }

    #[test]
    fn components_in_nbt_have_no_parent_in_lists() {
        use nbtx::Value;
        let text = |text: &str, color: &str| {
            Value::Compound([("text", text), ("color", color)].map(|(key, value)| (key.into(), Value::String(value.into()))).into())
        };
        let list = Value::List(vec![text("a", "red"), Value::String("b".into())]);
        assert_eq!(convert_nbt_tag_raw(&list, "en_us"), "§ca§rb");
        // The argument has the style around the translation, not the one of it
        let translation = Value::Compound(
            [
                ("translate".into(), Value::String("%s!".into())),
                ("color".into(), Value::String("red".into())),
                ("with".into(), Value::List(vec![Value::String("a".into())])),
            ]
            .into(),
        );
        assert_eq!(convert_nbt_tag_raw(&translation, "en_us"), "§ca!");
        let mut outer = Value::Compound([("text".into(), Value::String("b".into())), ("color".into(), Value::String("blue".into()))].into());
        if let Value::Compound(outer) = &mut outer {
            outer.insert("extra".into(), Value::List(vec![translation]));
        }
        assert_eq!(convert_nbt_tag_raw(&outer, "en_us"), "§9ba§r§c!");
        assert_eq!(convert_nbt_tag_raw(&Value::Int(1), "en_us"), "");
    }

    #[test]
    fn test_convert_message_lenient() {
        // JSON should be parsed
        assert_eq!(
            convert_message_lenient(r#"{"text":"Hello"}"#, "en_US"),
            "§rHello"
        );

        // Plain text should pass through
        assert_eq!(
            convert_message_lenient("Plain text", "en_US"),
            "§rPlain text"
        );

        // Invalid JSON falls back to plain text
        assert_eq!(
            convert_message_lenient("{invalid json", "en_US"),
            "§r{invalid json"
        );

        // Empty string
        assert_eq!(convert_message_lenient("", "en_US"), "");
    }

    #[test]
    fn test_color_to_code() {
        assert_eq!(color_to_code("red"), Some('c'));
        assert_eq!(color_to_code("dark_blue"), Some('1'));
        assert_eq!(color_to_code("gold"), Some('6'));
        assert_eq!(color_to_code("unknown"), None);
    }

    /// Hex colors that exactly match one of `COLOR_PALETTE`'s entries must resolve to that
    /// exact character (distance 0, matching Java's early-exit on `distance == 0`).
    #[test]
    fn test_color_to_code_hex_exact_matches() {
        // Exact standard colors
        assert_eq!(color_to_code("#000000"), Some('0')); // black
        assert_eq!(color_to_code("#FFFFFF"), Some('f')); // white
        assert_eq!(color_to_code("#FF5555"), Some('c')); // red
        // Exact material colors - these only exist because of the extended palette
        assert_eq!(color_to_code("#2CBAA8"), Some('s')); // Diamond
        assert_eq!(color_to_code("#21497B"), Some('t')); // Lapis
        assert_eq!(color_to_code("#9A5CC6"), Some('u')); // Amethyst
        assert_eq!(color_to_code("#EB7214"), Some('v')); // Resin
        assert_eq!(color_to_code("#DDD605"), Some('g')); // Minecoin Gold
        assert_eq!(color_to_code("#E3D4D1"), Some('h')); // Quartz
    }

    /// Non-exact hex colors must resolve via the same hue-weighted HSV nearest-match Java's
    /// Adventure library uses (`TextColor.nearestColorTo` / `TextColorImpl.distance`), not a
    /// naive RGB Euclidean distance. These expected values were independently computed by
    /// reimplementing Java's exact algorithm (HSVLike.fromRGB + TextColorImpl.distance) in
    /// Python and are non-obvious under a naive metric - e.g. pure red (#FF0000) is *closer*
    /// to Resin than to the standard "red" once hue is weighted 3x - which is exactly the
    /// behavior this test guards against silently regressing to an invented heuristic.
    #[test]
    fn test_color_to_code_hex_nearest_match() {
        assert_eq!(color_to_code("#FF0000"), Some('v')); // pure red -> Resin, not "red"
        assert_eq!(color_to_code("#123456"), Some('t')); // dark blue-gray -> Lapis
        assert_eq!(color_to_code("#ABCDEF"), Some('b')); // pale blue -> aqua
    }

    #[test]
    fn test_color_to_code_hex_invalid_returns_none() {
        assert_eq!(color_to_code("RED"), None);
        assert_eq!(color_to_code("#FFF"), color_to_code("#000FFF"));
        assert_eq!(color_to_code("#GGGGGG"), None); // not hex digits
        assert_eq!(color_to_code("not-a-color"), None);
    }

    /// End-to-end: a text component with an arbitrary RGB color converts through the full
    /// `convert_message` pipeline to the nearest Bedrock legacy formatting code.
    #[test]
    fn test_convert_message_json_hex_color() {
        let result = convert_message(r##"{"text":"Diamond text","color":"#2CBAA8"}"##, "en_US");
        assert!(result.contains("Diamond text"));
        assert!(result.contains("\u{00A7}s"));
    }
}
