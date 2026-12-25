//! Message translation utilities
//!
//! Ported from: org/geysermc/geyser/translator/text/MessageTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/text/MessageTranslator.java
//!
//! Provides utilities for translating and processing chat messages
//! between Bedrock and Java Edition formats.

use bedrock_protocol_rs::packet::{TextPacket, TextType};
use geyserite_protocol_java::data::NbtComponentSerializer;
use geyserite_protocol_java::packets::ChatTypeHolder;
use geyserite_protocol_java::JavaProtocolError;
use serde::Deserialize;
use serde_json::Value;
use uuid::Uuid;

use crate::registry::java::JavaRegistries;
use crate::session::GeyserSession;
use crate::text::chat_decoration::{chat_style, ChatDecoration, Parameter};
use crate::text::{chat_color, GeyserLocale, MinecraftLocale};
use crate::translator::component;
use crate::translator::component_node::Node;
use crate::util::get_character_width;

pub use crate::translator::bedrock_style_writer::BedrockStyle;

/// Minecraft color code escape character (section sign)
pub const COLOR_ESCAPE: char = '\u{00A7}';

/// Maximum message length allowed
pub const MAX_MESSAGE_LENGTH: usize = 256;

/// Reset format code
pub const RESET: &str = "\u{00A7}r";

/// What the player sees instead of a broken message
const ERROR_MESSAGE: &str = "§cReport to Geyser";

/// Converts a Java message to Bedrock's legacy format, with a leading reset: in some places
/// Bedrock has built-in colors.
///
/// The message is a component in JSON, anything else is plain text.
///
/// Ported from: `MessageTranslator.convertMessage(Component, String)`
pub fn convert_message(message: &str, locale: &str) -> String {
    component::to_bedrock(&Node::parse(message), locale, true)
}

/// Converts a Java message like [`convert_message`], but without the leading reset.
///
/// Ported from: `MessageTranslator.convertMessageRaw(Component, String)`
pub fn convert_message_raw(message: &str, locale: &str) -> String {
    component::to_bedrock(&Node::parse(message), locale, false)
}

/// Converts a Java message to Bedrock's legacy format without the colors of its components.
///
/// Ported from: `MessageTranslator.convertNoColorMessage(Component, String)`
pub fn convert_no_color_message(message: &str, locale: &str) -> String {
    component::to_bedrock_without_colors(&Node::parse(message), locale)
}

/// Converts a Java message for a place where the Bedrock client already puts its own format codes
/// in front of the text, such as item names and lore. Codes are only written where the style of
/// the message differs from that.
///
/// `message` has its base style, such as the color of the item's rarity. `client` is what the
/// client applies, without a color if that is unknown, so one is always written. `trailing` is the
/// style to switch back to at the end if the client appends more text.
///
/// Ported from: `MessageTranslator.convertMessageAfterClientStyle(Component, String, Style, Style)`
pub fn convert_message_after_client_style(
    message: &str,
    locale: &str,
    client: BedrockStyle,
    trailing: Option<BedrockStyle>,
) -> String {
    component::to_bedrock_after(&Node::parse(message), locale, client, trailing)
}

/// Converts a text in Java's legacy format.
///
/// Ported from: `MessageTranslator.convertLegacyMessage(String, String)`
pub fn convert_legacy_message(message: &str) -> String {
    component::legacy_to_bedrock(message, true)
}

/// The JSON of a component in NBT, which is empty if there is no tag.
///
/// Ported from: `MessageTranslator.componentFromNbtTag(Object)`
pub fn component_from_nbt_tag(tag: Option<&nbtx::Value>) -> Result<String, JavaProtocolError> {
    match tag {
        Some(tag) => NbtComponentSerializer::tag_component_to_json(tag),
        None => Ok(r#""""#.to_string()),
    }
}

/// Converts a component in NBT like [`convert_message`]. Prefer [`convert_lenient_nbt_message`].
///
/// Ported from: `MessageTranslator.convertNbtMessage(Object, String)`
pub fn convert_nbt_message(tag: Option<&nbtx::Value>, locale: &str) -> Result<String, JavaProtocolError> {
    Ok(convert_message(&component_from_nbt_tag(tag)?, locale))
}

/// Converts a component in NBT. Blank texts stay as they are, and a tag that is no component
/// becomes an error message.
///
/// Ported from: `MessageTranslator.convertLenientNbtMessage(Object, String)`
pub fn convert_lenient_nbt_message(tag: Option<&nbtx::Value>, locale: &str) -> String {
    match tag {
        None => String::new(),
        Some(nbtx::Value::String(text)) if text.chars().all(is_java_whitespace) => text.clone(),
        Some(nbtx::Value::List(list)) if list.is_empty() => String::new(),
        tag => convert_nbt_message(tag, locale).unwrap_or_else(|error| {
            tracing::debug!("Failed to translate a message in NBT: {error}");
            ERROR_MESSAGE.to_string()
        }),
    }
}

/// The lines of a sign. They are converted one by one: the list can have both texts and
/// components.
///
/// Ported from: `MessageTranslator.signTextFromNbtTag(GeyserSession, Object)`
pub fn sign_text_from_nbt_tag(tag: &nbtx::Value, locale: &str) -> Vec<String> {
    let nbtx::Value::List(lines) = tag else {
        tracing::debug!("Failed to translate the text of a sign, it isn't a list of components");
        return vec![ERROR_MESSAGE.to_string()];
    };
    let lines = lines.iter().map(|line| {
        let component = component_from_nbt_tag(Some(NbtComponentSerializer::unwrap_list_element(line)))?;
        Ok(convert_message_raw(&component, locale))
    });
    lines.collect::<Result<_, JavaProtocolError>>().unwrap_or_else(|error| {
        tracing::debug!("Failed to translate the text of a sign: {error}");
        vec![ERROR_MESSAGE.to_string()]
    })
}

/// Converts components for a player, so code that shows texts only needs this instead of the
/// session.
///
/// Ported from: org/geysermc/geyser/translator/text/TextTranslator.java
pub trait TextTranslator {
    /// Converts a component to Bedrock's legacy format
    fn convert_text(&self, component: &str) -> String;
}

impl TextTranslator for GeyserSession {
    fn convert_text(&self, component: &str) -> String {
        convert_message(component, &self.locale())
    }
}

/// Converts components to a language
pub struct LocaleTranslator<'a>(pub &'a str);

/// Ported from: `TextTranslator.forLocale(String)`
impl TextTranslator for LocaleTranslator<'_> {
    fn convert_text(&self, component: &str) -> String {
        convert_message(component, self.0)
    }
}

/// Whether Java counts a character as a whitespace or space
fn is_java_space(c: char) -> bool {
    matches!(c, '\u{1c}'..='\u{1f}') || c.is_whitespace() && c != '\u{85}'
}

/// Whether Java counts a character as a whitespace, which the spaces that don't break aren't
fn is_java_whitespace(c: char) -> bool {
    is_java_space(c) && !matches!(c, '\u{a0}' | '\u{2007}' | '\u{202f}')
}

/// Whether a text is empty or has only whitespaces and spaces, also those that don't break.
///
/// Ported from: `MessageTranslator.isJavaBlank(String)`
pub fn is_java_blank(text: &str) -> bool {
    text.chars().all(is_java_space)
}

/// When the wrapped text would become longer than this, the rest of it isn't shown. This limit is
/// ours: the lines get their formats again, so with a small width they can take far more memory than
/// the text.
const MAX_WRAPPED_LENGTH: usize = 512 * 1024;

/// Breaks the lines of a text in Bedrock's legacy format where Java would, `width` is in pixels.
///
/// Ported from: `MessageTranslator.wrapLines(String, int)`
pub fn wrap_lines(text: &str, width: i32) -> String {
    if text.is_empty() {
        return String::new();
    }
    let mut lines = String::new();
    // Bedrock only keeps colors across new lines, so every line gets the formats that are active
    let mut formatting = String::new();
    for line in text.split('\n') {
        let Some(formatting_at_end) = wrap_line(formatting, line, width, &mut lines) else { break };
        formatting = formatting_at_end;
    }
    lines
}

/// Adds a format to the active ones. Java adds it again if it is active already, which looks the same.
/// No client knows a format that isn't ASCII, so these aren't repeated in the next lines.
fn add_format(formatting: &mut String, code: char) {
    if code.is_ascii() {
        let format = String::from_iter([COLOR_ESCAPE, code]);
        if let Some(position) = formatting.find(&format) {
            formatting.replace_range(position..position + format.len(), "");
        }
        formatting.push_str(&format);
    }
}

/// Returns the formats that are active at the end of the line, or nothing if there is no more room
fn wrap_line(mut prefix: String, line: &str, width: i32, lines: &mut String) -> Option<String> {
    let mut formatting = prefix.clone();
    let mut bold = prefix.contains(chat_color::BOLD);
    let mut start = 0;
    let mut line_width = 0;
    // Where the line can break, with the formats there
    let mut last_space: Option<(usize, String, bool)> = None;

    let mut position = 0;
    while let Some(c) = line[position..].chars().next() {
        let next = position + c.len_utf8();
        if c == COLOR_ESCAPE {
            if let Some(code) = line[next..].chars().next() {
                position = next + code.len_utf8();
                let code = code.to_ascii_lowercase();
                // Colors reset any other format
                if code == 'r' || code.is_ascii_hexdigit() {
                    formatting.clear();
                    bold = false;
                }
                if code != 'r' {
                    add_format(&mut formatting, code);
                    bold |= code == 'l';
                }
                continue;
            }
        }
        if c == ' ' {
            last_space = Some((position, formatting.clone(), bold));
        }
        // Java measures UTF-16 code units
        let char_width = (get_character_width(c) + i32::from(bold)) * c.len_utf16() as i32;
        if line_width > 0 && line_width + char_width > width {
            match last_space.take().filter(|(space, ..)| *space > start) {
                Some((space, formatting_at_space, bold_at_space)) => {
                    // The space isn't shown
                    add_line(prefix + &line[start..space], lines)?;
                    start = space + 1;
                    formatting = formatting_at_space;
                    bold = bold_at_space;
                }
                None => {
                    add_line(prefix + &line[start..position], lines)?;
                    start = position;
                }
            }
            prefix = formatting.clone();
            line_width = 0;
            position = start;
            continue;
        }
        line_width += char_width;
        position = next;
    }
    add_line(prefix + &line[start..], lines)?;
    Some(formatting)
}

/// Returns nothing if there is no room for the line
fn add_line(line: String, lines: &mut String) -> Option<()> {
    if lines.len() + line.len() > MAX_WRAPPED_LENGTH {
        return None;
    }
    if !lines.is_empty() {
        lines.push('\n');
    }
    lines.push_str(&line);
    // Bedrock drops lines without a text, so they need something to show
    let mut chars = line.chars();
    let has_text = loop {
        match chars.next() {
            None => break false,
            Some(COLOR_ESCAPE) if chars.next().is_some() => {}
            Some(_) => break true,
        }
    };
    if !has_text {
        lines.push('\u{a0}');
    }
    Some(())
}

/// Converts a Java message to its text, without any formats.
///
/// Ported from: `MessageTranslator.convertToPlainText(Component, String)`
pub fn convert_component_to_plain_text(message: &str, locale: &str) -> String {
    component::to_plain_text(&Node::parse(message), locale)
}

/// Parses a component. A text that isn't JSON is the text of the component: components that are
/// just a string in NBT arrive here without quotes.
pub(crate) fn parse_component(message: &str) -> serde_json::Value {
    let parsed = if message.starts_with(['{', '[', '"']) { from_json(message) } else { None };
    parsed.unwrap_or_else(|| message.into())
}

/// Parses a component in JSON.
///
/// serde stops at 128 levels, and every `extra` takes two. In Java components are NBT, which can
/// have 513 levels.
pub(crate) fn from_json<'a, T: Deserialize<'a>>(json: &'a str) -> Option<T> {
    const MAX_LEVELS: usize = 513;
    let (mut levels, mut in_text, mut escaped) = (0usize, false, false);
    for byte in json.bytes() {
        match byte {
            _ if escaped => escaped = false,
            b'\\' => escaped = true,
            b'"' => in_text = !in_text,
            b'{' | b'[' if !in_text => levels += 1,
            b'}' | b']' if !in_text => levels = levels.saturating_sub(1),
            _ => {}
        }
        if levels > MAX_LEVELS {
            return None;
        }
    }
    let mut deserializer = serde_json::Deserializer::from_str(json);
    deserializer.disable_recursion_limit();
    let component = T::deserialize(&mut deserializer).ok()?;
    deserializer.end().ok()?;
    Some(component)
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

/// The value of a color like `red` or `#RRGGBB`
///
/// Ported from: `net.kyori.adventure.text.format.TextColor.value()`
pub(crate) fn color_to_rgb(color: &str) -> Option<i32> {
    let (r, g, b) = parse_hex_color(color).or_else(|| {
        let index = COLOR_NAMES.iter().position(|name| *name == color)?;
        let (_, r, g, b) = COLOR_PALETTE[index];
        Some((r, g, b))
    })?;
    Some(i32::from_be_bytes([0, r, g, b]))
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

/// The text of a message that is either a component in JSON or a text in the legacy format.
///
/// Ported from: `MessageTranslator.convertToPlainTextLenient(String, String)`
pub fn convert_to_plain_text_lenient(message: &str, locale: &str) -> String {
    let is_object = message.starts_with('{') && message.ends_with('}');
    let component = if is_object { from_json::<Node>(message) } else { None };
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
            let registries = session.java_registries();
            let chat_type = registries.registry(JavaRegistries::CHAT_TYPE).get(*id);
            let decoration = chat_type.and_then(Option::as_ref);
            decoration.map(|chat| chat.decorate(message, sender_name, target_name))
        }
        ChatTypeHolder::Custom(chat_type) => {
            let chat = &chat_type.chat;
            let parameters = chat.parameters.iter();
            let decoration = ChatDecoration {
                translation_key: chat.translation_key.clone(),
                parameters: parameters.filter_map(|name| Parameter::by_name(name)).collect(),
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
        let is_whitespace = is_java_whitespace(c);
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

    result.trim_matches(|c| c <= ' ').to_string()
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
    fn components_nest_as_deep_as_in_nbt() {
        let nest = |count: usize| {
            let open = r#"{"text":"","extra":["#.repeat(count);
            format!(r#"{open}"[a\\\"[["{}"#, "]}".repeat(count))
        };
        std::thread::Builder::new()
            .stack_size(2 << 20)
            .spawn(move || {
                assert_eq!(convert_message_raw(&nest(1), "en_us"), "[a\\\"[[");
                assert_eq!(convert_message_raw(&nest(256), "en_us"), "[a\\\"[[");
                assert_eq!(convert_component_to_plain_text(&nest(256), "en_us"), "[a\\\"[[");
                assert_eq!(from_json::<Node>(&nest(257)), None);
                assert_eq!(from_json::<Node>(&nest(100_000)), None);
                assert_eq!(from_json::<Value>("[] []"), None);
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn chat_types_decorate_the_message() {
        use Parameter::{Content, Sender, Target};
        let decorate = |key: &str, parameters: &[Parameter], style: &str| {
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
        assert_eq!(normalize_space("a\u{a0}\u{a0} b\u{a0}"), "a   b");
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
            (r#"{"text":"\n\n\n\n"}"#, "§r\n\n\n\n"),
            (r#"{"text":""}"#, ""),
            (r#"{"text":"§r§eGame Selector"}"#, "§r§eGame Selector"),
            (r#"{"text":"§r§r§d[Test]§r"}"#, "§r§d[Test]"),
        ] {
            assert_eq!(convert_message(json, "en_US"), expected, "{json}");
        }
    }

    /// Ported from: `MessageTranslatorTest.convertNoColorMessageEndsStyles`
    #[test]
    fn messages_without_colors_end_their_styles() {
        for (component, expected) in [
            (
                r#"{"text":"","extra":[{"text":"Title","color":"red","bold":true},{"text":"\nbody","color":"red"}]}"#,
                "§lTitle§r\nbody",
            ),
            (
                r##"{"text":"","extra":[{"text":"Title","color":"#123456","bold":true},{"text":"\nbody","color":"#123456"}]}"##,
                "§lTitle§r\nbody",
            ),
            (r#"{"text":"§aGreen §fWhite"}"#, "§r§aGreen §r§fWhite"),
            (r#"{"text":"plain"}"#, "plain"),
            (r#"{"text":"§lTitle §cRed"}"#, "§lTitle §r§cRed"),
            (r##"{"translate":"%s","color":"#123456","with":[{"text":"5","color":"#123456"}]}"##, "5"),
        ] {
            assert_eq!(convert_no_color_message(component, "en_US"), expected, "{component}");
        }
    }

    /// The width of `a`, `b` and `c` is 6, a space has 4, bold adds 1
    ///
    /// Ported from: `MessageTranslatorTest.wrapLines`
    #[test]
    fn lines_are_wrapped_like_java() {
        for (text, width, expected) in [
            // No wrapping needed
            ("", 100, ""),
            ("hello", 100, "hello"),
            ("aaa", 18, "aaa"),
            // Breaks at the last space, dropping it
            ("aaa bbb", 30, "aaa\nbbb"),
            ("aaa bbb ccc", 50, "aaa bbb\nccc"),
            // Breaks mid-word when there is no space to break at
            ("aaaaaa", 20, "aaa\naaa"),
            // A single character wider than the limit still gets its own line
            ("aaa", 3, "a\na\na"),
            // Formats take no width and are carried onto wrapped lines
            ("§caaa bbb", 30, "§caaa\n§cbbb"),
            ("aaa §cbbb", 30, "aaa\n§cbbb"),
            // Bold characters are one pixel wider
            ("aaa", 20, "aaa"),
            ("§laaa", 20, "§laa\n§la"),
            ("§c§laaa", 20, "§c§laa\n§c§la"),
            ("§Laaa", 20, "§Laa\n§la"),
            // A color resets bold
            ("§l§caaa", 20, "§l§caaa"),
            // Existing newlines are kept and formats are carried across them
            ("§ca\nb", 100, "§ca\n§cb"),
            // A reset clears them
            ("§ca§rb\nc", 100, "§ca§rb\nc"),
            // Lines without a text get a space that doesn't break, so they still render
            ("a\n\nb\n", 100, "a\n\u{a0}\nb\n\u{a0}"),
            ("§c\nb", 100, "§c\u{a0}\n§cb"),
            ("§ca\n\nb", 100, "§ca\n§c\u{a0}\n§cb"),
            // Not in the Java test
            ("aé😀é", 23, "aé\n😀é"),
            ("a§", 100, "a§"),
        ] {
            assert_eq!(wrap_lines(text, width), expected, "{text} with {width}");
        }
    }

    #[test]
    fn wrapped_lines_do_not_fill_the_memory() {
        // What follows a letter belongs to its line, although only the next one shows it
        let lines = |line: &str| format!("{}§la", format!("{line}\n").repeat(7999));
        assert_eq!(wrap_lines(&"§la".repeat(8000), 1), lines("§la§l"));
        // What was active last stays the last one
        assert_eq!(wrap_lines("§g§h§gab", 1), "§g§h§ga\n§h§gb");

        // Every format that a client could know
        let formats: String = ('!'..='~').filter(|code| !code.is_ascii_hexdigit() && *code != 'r').flat_map(|code| ['§', code]).collect();
        for text in ["§c§l§oa".repeat(100_000), format!("{formats}{}", "\n".repeat(8000)), formats + &"a".repeat(8000)] {
            for width in [1, i32::MAX] {
                let long = wrap_lines(&text, width).len();
                assert!(long < MAX_WRAPPED_LENGTH + 10, "{} became {long}", text.len());
            }
        }
        let unknown = (0..20_000).filter_map(|code| char::from_u32(0x4e00 + code)).flat_map(|code| ['§', code, 'a']);
        let unknown = wrap_lines(&unknown.collect::<String>(), 1);
        assert!(unknown.ends_with("\na§鰟\na"), "{}", unknown.len());
        assert!(wrap_lines(&"\n".repeat(2_000_000), 1).len() < MAX_WRAPPED_LENGTH + 100);
    }

    #[test]
    fn blank_texts_of_java() {
        assert!(is_java_blank(""));
        assert!(is_java_blank(" \t\n\u{1f}\u{a0}\u{2007}\u{3000}"));
        assert!(!is_java_blank("\u{85}"));
        assert!(!is_java_blank("\u{200b}"));
        assert!(!is_java_blank(" a "));
    }

    #[test]
    fn messages_in_the_legacy_format() {
        assert_eq!(convert_legacy_message("§m§nBold Underline"), "§rBold Underline");
        assert_eq!(convert_legacy_message("§r§r§d[Test]§r"), "§r§d[Test]");
        // This isn't parsed
        assert_eq!(convert_legacy_message(r#"{"text":"a"}"#), r#"§r{"text":"a"}"#);
    }

    #[test]
    fn translators_know_the_language() {
        let translator: &dyn TextTranslator = &LocaleTranslator("en_us");
        assert_eq!(translator.convert_text(r#"{"text":"a","color":"red"}"#), "§r§ca");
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
    fn components_in_nbt() {
        use nbtx::Value;
        let string = |text: &str| Value::String(text.into());
        let red = |key: &str, text| Value::Compound([(key.into(), string(text)), ("color".into(), string("red"))].into());
        let convert = |tag: &Value| convert_lenient_nbt_message(Some(tag), "en_us");

        assert_eq!(convert(&red("text", "a")), "§r§ca");
        // The first one of a list is the parent of the others
        assert_eq!(convert(&Value::List(vec![red("text", "a"), string("b")])), "§r§cab");
        assert_eq!(convert_lenient_nbt_message(None, "en_us"), "");
        assert_eq!(convert(&Value::List(vec![])), "");
        assert_eq!(convert(&string(" \n")), " \n");
        assert_eq!(convert(&string("\u{a0}")), "§r\u{a0}");
        assert_eq!(convert(&Value::Compound([("a".into(), Value::Int(1))].into())), "§cReport to Geyser");
        assert_eq!(convert_nbt_message(None, "en_us").unwrap(), "");
        assert!(convert_nbt_message(Some(&Value::Compound(Default::default())), "en_us").is_err());
    }

    #[test]
    fn lines_of_a_sign_have_no_parent() {
        use nbtx::Value;
        let compound = |entries: &[(&str, &str)]| {
            Value::Compound(entries.iter().map(|(key, value)| (key.to_string(), Value::String(value.to_string()))).collect())
        };
        // A list with both has its texts in a compound
        let lines = Value::List(vec![compound(&[("text", "a"), ("color", "red")]), compound(&[("", "b")])]);
        assert_eq!(sign_text_from_nbt_tag(&lines, "en_us"), ["§ca", "b"]);
        assert_eq!(sign_text_from_nbt_tag(&Value::List(vec![]), "en_us"), [""; 0]);
        assert_eq!(sign_text_from_nbt_tag(&Value::Int(1), "en_us"), ["§cReport to Geyser"]);
        let broken = Value::List(vec![compound(&[("text", "a")]), compound(&[("a", "b"), ("c", "d")])]);
        assert_eq!(sign_text_from_nbt_tag(&broken, "en_us"), ["§cReport to Geyser"]);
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
