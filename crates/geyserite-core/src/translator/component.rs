//! The style-aware conversion of text components to Bedrock's legacy format
//!
//! Ported from: org/geysermc/geyser/translator/text/MessageTranslator.java
//! Ported from: org/geysermc/geyser/text/MinecraftTranslationRegistry.java
//!
//! Java renders translations into an Adventure component, which Adventure's
//! `LegacyComponentSerializer` writes with Bedrock's formats. Both happens in one pass here: a
//! [`Flattener`] walks through the components and tells an [`Output`] their texts and styles.

use std::borrow::Cow;

use super::bedrock_style_writer::{BedrockStyle, BedrockStyleWriter};
use super::component_node::{Fields, Node};
use crate::text::MinecraftLocale;
use crate::translator::text::{color_to_code, is_named_color, COLOR_ESCAPE, RESET};
use crate::translator::text_budget::{Full, TextRoom};

/// The colors of Bedrock. Unlike Java it has no strikethrough and underline, `m` and `n` are colors.
const COLORS: &str = "0123456789abcdefghijmnpqstuv";

/// Obfuscated, bold and italic. More than one can be active at once.
pub(super) const DECORATIONS: &str = "klo";

/// How deep translations without a text can be nested in each other
const NESTING_LIMIT: usize = 30;

const MAX_DEPTH: usize = 512;

/// The decorations of a component, and their format
const DECORATION_KEYS: [(&str, Option<char>); 5] = [
    ("obfuscated", Some('k')),
    ("bold", Some('l')),
    ("strikethrough", None),
    ("underlined", None),
    ("italic", Some('o')),
];

/// The color of a text. Adventure compares RGB colors by reference, so every component with one has
/// its own color, even if they look the same.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Color {
    code: char,
    /// 0 for the named colors
    id: usize,
}

#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
enum Format {
    #[default]
    Reset,
    Color(Color),
    Decoration(usize),
}

#[derive(Clone, Copy, Default, Debug)]
struct Style {
    color: Option<Color>,
    /// Whether each of [`DECORATION_KEYS`] is active
    decorations: [bool; 5],
    /// Whether a decoration ended here, which only a reset can do
    needs_reset: bool,
}

/// Where the texts and styles of a component go
pub(super) trait Output {
    fn push_style(&mut self, _component: &Fields) {}
    fn pop_style(&mut self) {}
    fn text(&mut self, text: &str);
}

/// Whether a component turns a decoration on or off
pub(super) fn decoration(component: &Fields, key: &str) -> Option<bool> {
    match component.get(key)? {
        Node::Bool(value) => Some(*value),
        // NBT doesn't have booleans
        Node::Number(value) => Some(value.as_f64() != Some(0.0)),
        _ => None,
    }
}

/// The text without any style
impl Output for String {
    fn text(&mut self, text: &str) {
        self.push_str(text);
    }
}

/// Writes Java's legacy format, where a color also resets the decorations
///
/// Ported from: `LegacyComponentSerializerImpl.Cereal`
#[derive(Default)]
struct LegacyWriter {
    output: String,
    /// The style of every open component. The ones after `depth` are kept: an open reset stays open.
    styles: Vec<Style>,
    depth: usize,
    /// The style that was written last
    current: Style,
    last_written: Format,
    colors: usize,
    without_colors: bool,
}

impl LegacyWriter {
    fn write(&mut self, format: Format) {
        if self.last_written != format {
            let code = match format {
                Format::Reset => Some('r'),
                Format::Color(color) => Some(color.code),
                Format::Decoration(index) => DECORATION_KEYS[index].1,
            };
            // Bedrock doesn't have a format for all of them
            let Some(code) = code else { return };
            push_code(&mut self.output, code);
        }
        self.last_written = format;
    }

    fn write_full_style(&mut self, style: Style) {
        self.write(style.color.map_or(Format::Reset, Format::Color));
        for index in (0..DECORATION_KEYS.len()).filter(|index| style.decorations[*index]) {
            self.write(Format::Decoration(index));
        }
        self.current = style;
    }
}

impl Output for LegacyWriter {
    fn push_style(&mut self, component: &Fields) {
        let mut style = match self.depth {
            0 => Style::default(),
            depth => self.styles[depth - 1],
        };
        if self.depth == self.styles.len() {
            self.styles.push(Style::default());
        }
        style.needs_reset = self.styles[self.depth].needs_reset;

        if let Some(name) = component.get("color").and_then(Node::as_str).filter(|_| !self.without_colors) {
            if let Some(code) = color_to_code(name) {
                self.colors += 1;
                let id = if is_named_color(name) { 0 } else { self.colors };
                style.color = Some(Color { code, id });
            }
        }
        for (active, (key, _)) in style.decorations.iter_mut().zip(DECORATION_KEYS) {
            let Some(value) = decoration(component, key) else { continue };
            style.needs_reset |= *active && !value;
            *active = value;
        }
        self.styles[self.depth] = style;
        self.depth += 1;
    }

    fn pop_style(&mut self) {
        self.depth -= 1;
    }

    fn text(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        let style = self.styles[self.depth - 1];
        let color_changed = style.color != self.current.color;
        if std::mem::take(&mut self.styles[self.depth - 1].needs_reset) && !color_changed {
            self.write(Format::Reset);
        }
        let ended = self.current.decorations.iter().zip(style.decorations).any(|(old, new)| *old && !new);
        if color_changed || ended || self.last_written == Format::Reset {
            self.write_full_style(style);
        } else {
            for index in 0..DECORATION_KEYS.len() {
                if style.decorations[index] && !self.current.decorations[index] {
                    self.current.decorations[index] = true;
                    self.write(Format::Decoration(index));
                }
            }
        }
        self.output.push_str(text);
    }
}

/// A piece of a translated text
enum Part<'a> {
    Text(&'a str),
    Argument(usize),
}

/// Splits a text at its `%s` and `%1$s`
fn split_arguments(pattern: &str) -> Vec<Part<'_>> {
    let mut parts = Vec::new();
    let mut next_argument = 0;
    let mut text_start = 0;
    let mut position = 0;
    while let Some(found) = pattern[position..].find('%') {
        let start = position + found;
        let rest = &pattern[start + 1..];
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        let (index, length) = if rest.starts_with('s') {
            next_argument += 1;
            (Some(next_argument - 1), 2)
        } else if digits > 0 && rest[digits..].starts_with("$s") {
            let index = rest[..digits].parse::<usize>().ok().and_then(|index| index.checked_sub(1));
            (Some(index.unwrap_or(usize::MAX)), digits + 3)
        } else {
            (None, 1)
        };
        position = start + length;
        if let Some(index) = index {
            parts.push(Part::Text(&pattern[text_start..start]));
            parts.push(Part::Argument(index));
            text_start = position;
        }
    }
    parts.push(Part::Text(&pattern[text_start..]));
    parts
}

#[derive(Debug)]
enum Stop {
    /// Components are nested too deep. Java doesn't show anything of them.
    TooDeep,
    /// What was written until here is shown.
    Full,
}

impl From<Full> for Stop {
    fn from(_: Full) -> Self {
        Self::Full
    }
}

struct Flattener<'a, O> {
    locale: &'a str,
    output: O,
    /// How deep translations can be nested, None to show their keys instead
    nesting_limit: Option<usize>,
    room: TextRoom,
}

impl<'a, O: Output> Flattener<'a, O> {
    fn new(locale: &'a str, output: O, nesting_limit: Option<usize>) -> Self {
        Self { locale, output, nesting_limit, room: TextRoom::new() }
    }

    fn text(&mut self, text: &str) -> Result<(), Stop> {
        let (text, result) = self.room.fit(text);
        self.output.text(text);
        Ok(result?)
    }

    fn flatten(&mut self, component: &Node, depth: usize, nested: usize) -> Result<(), Stop> {
        self.open(component, depth, nested)?;
        self.output.pop_style();
        Ok(())
    }

    /// Like `flatten`, but the style of the component stays for others that belong to it
    fn open(&mut self, component: &Node, depth: usize, nested: usize) -> Result<(), Stop> {
        if depth > MAX_DEPTH || self.nesting_limit.is_some_and(|limit| nested > limit) {
            return Err(Stop::TooDeep);
        }
        self.room.work(1)?;
        match component {
            // The first one is the parent of the others
            Node::Array(components) => {
                let Some((first, others)) = components.split_first() else {
                    self.output.push_style(&Fields::default());
                    return Ok(());
                };
                self.open(first, depth, nested)?;
                for component in others {
                    self.flatten(component, depth + 1, nested)?;
                }
            }
            Node::Object(component) => {
                let color = component.get("color").and_then(Node::as_str);
                self.room.work(color.map_or(0, str::len))?;
                self.output.push_style(component);
                self.content(component, depth, nested)?;
                match component.get("extra") {
                    Some(Node::Array(extra)) => {
                        for component in extra {
                            self.flatten(component, depth + 1, nested)?;
                        }
                    }
                    Some(extra) => self.flatten(extra, depth + 1, nested)?,
                    None => {}
                }
            }
            literal => {
                self.output.push_style(&Fields::default());
                self.text(&literal_text(literal))?;
            }
        }
        Ok(())
    }

    /// What a component shows itself, without its `extra`
    fn content(&mut self, component: &Fields, depth: usize, nested: usize) -> Result<(), Stop> {
        let string = |key| component.get(key).and_then(Node::as_str);
        // Lists in NBT have texts as a component with an empty key
        if let Some(text) = component.get("text").or_else(|| component.get("")) {
            self.text(&literal_text(text))?;
        } else if let Some(key) = string("translate") {
            let arguments = match component.get("with") {
                Some(Node::Array(arguments)) => arguments.as_slice(),
                Some(argument) => std::slice::from_ref(argument),
                None => &[],
            };
            return self.translation(key, string("fallback"), arguments, depth, nested);
        } else if component.get("score").is_some() {
            // Adventure 5 shows no value that is sent along either, the server has to resolve it
        } else if let Some(text) = string("selector").or_else(|| string("keybind")) {
            self.text(text)?;
        } else if component.get("nbt").is_some() {
            // Java doesn't show these, the server has to resolve them
        } else if let Some(sprite) = string("sprite") {
            let sprite = minimal_key(sprite);
            let text = match minimal_key(string("atlas").unwrap_or("blocks")) {
                "blocks" => format!("[{sprite}]"),
                atlas => format!("[{sprite}@{atlas}]"),
            };
            self.text(&text)?;
        } else if let Some(player) = component.get("player") {
            let name = player.as_str().or_else(|| player.get("name").and_then(Node::as_str));
            self.text(&format!("[{} head]", name.unwrap_or("unknown player")))?;
        }
        Ok(())
    }

    fn translation(
        &mut self,
        key: &str,
        fallback: Option<&str>,
        arguments: &[Node],
        depth: usize,
        nested: usize,
    ) -> Result<(), Stop> {
        self.room.work(key.len())?;
        let translated = MinecraftLocale::get_locale_string_if_present(key, self.locale)
            .or_else(|| fallback.map(str::to_string))
            .or_else(|| builtin_translation(key).map(str::to_string));
        let Some(translated) = translated else {
            return self.untranslated(key, arguments, depth, nested);
        };
        // An argument that doesn't exist shows nothing, but looking for it takes time
        self.room.work(translated.len())?;
        for part in split_arguments(&translated) {
            match part {
                Part::Text(text) => self.text(text)?,
                Part::Argument(index) => match arguments.get(index) {
                    Some(argument) => self.flatten(argument, depth + 1, nested)?,
                    // `MessageFormat` keeps the number of an argument that doesn't exist
                    None if index != usize::MAX => self.text(&format!("{{{index}}}"))?,
                    None => {}
                },
            }
        }
        Ok(())
    }

    /// Without a translation the key is the text that gets the arguments
    fn untranslated(&mut self, key: &str, arguments: &[Node], depth: usize, nested: usize) -> Result<(), Stop> {
        if self.nesting_limit.is_none() {
            return self.text(key);
        }
        for part in split_arguments(key) {
            match part {
                Part::Text("") => {}
                Part::Text(text) => self.flatten(&Node::String(text.into()), depth, nested + 1)?,
                Part::Argument(index) => {
                    if let Some(argument) = arguments.get(index) {
                        self.flatten(argument, depth, nested + 1)?;
                    }
                }
            }
        }
        Ok(())
    }
}

/// The text of a component that is just a value
fn literal_text<'a>(value: &'a Node) -> Cow<'a, str> {
    match value {
        Node::String(text) => Cow::Borrowed(text),
        Node::Number(number) => number.to_string().into(),
        Node::Bool(value) => value.to_string().into(),
        _ => "".into(),
    }
}

fn minimal_key(key: &str) -> &str {
    key.strip_prefix("minecraft:").unwrap_or(key)
}

/// Critical messages, for when the locale files aren't loaded
fn builtin_translation(key: &str) -> Option<&'static str> {
    Some(match key {
        // Disconnect messages
        "disconnect.timeout" => "Connection timed out",
        "disconnect.endOfStream" => "End of stream",
        "disconnect.overflow" => "Buffer overflow",
        "disconnect.genericReason" => "Disconnected",
        "disconnect.loginFailed" => "Login failed",
        "disconnect.kicked" => "Kicked by an operator",
        "disconnect.disconnected" => "Disconnected",
        "multiplayer.disconnect.banned" => "You are banned from this server",
        "multiplayer.disconnect.kicked" => "Kicked by an operator",
        "multiplayer.disconnect.flying" => "Flying is not enabled on this server",
        "multiplayer.disconnect.invalid_entity_attacked" => "Attacking an invalid entity",
        "multiplayer.disconnect.server_shutdown" => "Server closed",
        "multiplayer.disconnect.not_whitelisted" => "You are not whitelisted on this server",
        "multiplayer.disconnect.server_full" => "The server is full!",
        "multiplayer.disconnect.outdated_client" => "Outdated client!",
        "multiplayer.disconnect.outdated_server" => "Outdated server!",
        "multiplayer.disconnect.incompatible" => "Incompatible client!",
        "multiplayer.disconnect.duplicate_login" => "You logged in from another location",

        // Death messages
        "death.attack.player" => "%s was slain by %s",
        "death.attack.mob" => "%s was slain by %s",
        "death.attack.arrow" => "%s was shot by %s",
        "death.attack.explosion" => "%s was blown up by %s",
        "death.attack.explosion.player" => "%s was blown up by %s",
        "death.attack.fall" => "%s hit the ground too hard",
        "death.attack.outOfWorld" => "%s fell out of the world",
        "death.attack.drown" => "%s drowned",
        "death.attack.lava" => "%s tried to swim in lava",
        "death.attack.onFire" => "%s burned to death",
        "death.attack.inFire" => "%s went up in flames",
        "death.attack.starve" => "%s starved to death",
        "death.attack.cactus" => "%s was pricked to death",
        "death.attack.generic" => "%s died",
        "death.fell.accident.generic" => "%s fell from a high place",

        // Chat messages
        "chat.type.text" => "<%s> %s",
        "chat.type.announcement" => "[%s] %s",
        "chat.type.emote" => "* %s %s",
        "commands.message.display.incoming" => "%s whispers to you: %s",
        "commands.message.display.outgoing" => "You whisper to %s: %s",
        "sleep.skipping_night" => "Sleeping through the night",

        // Game events
        "multiplayer.player.joined" => "%s joined the game",
        "multiplayer.player.left" => "%s left the game",
        _ => return None,
    })
}

fn push_code(output: &mut String, code: char) {
    output.push(COLOR_ESCAPE);
    output.push(code);
}

/// The formats that a text in the legacy format has at some point
#[derive(Default, PartialEq)]
struct AppliedFormat {
    color: Option<char>,
    /// Whether each of [`DECORATIONS`] is active
    decorations: [bool; 3],
}

/// Adapts Java's legacy format to Bedrock, where a color doesn't reset the decorations but a new
/// line resets everything.
fn adapt_to_bedrock(legacy: &str, leading_reset: bool) -> String {
    let mut output = String::with_capacity(legacy.len() + 2);
    if leading_reset {
        output.push_str(RESET);
    }
    let mut applied = AppliedFormat::default();
    let mut last_was_reset = leading_reset;

    let mut chars = legacy.chars();
    while let Some(c) = chars.next() {
        let code = if c == COLOR_ESCAPE { chars.next() } else { None };
        let Some(code) = code else {
            output.push(c);
            last_was_reset = false;
            if c == '\n' {
                if let Some(color) = applied.color {
                    push_code(&mut output, color);
                }
                for (active, code) in applied.decorations.iter().zip(DECORATIONS.chars()) {
                    if *active {
                        push_code(&mut output, code);
                    }
                }
            }
            continue;
        };
        if last_was_reset && code == 'r' {
            continue;
        }
        if !last_was_reset && COLORS.contains(code) && applied != AppliedFormat::default() {
            output.push_str(RESET);
        }
        push_code(&mut output, code);
        last_was_reset = code == 'r';

        if code == 'r' {
            applied = AppliedFormat::default();
        } else if COLORS.contains(code) {
            applied = AppliedFormat { color: Some(code), ..AppliedFormat::default() };
        } else if let Some(index) = DECORATIONS.find(code) {
            applied.decorations[index] = true;
        }
    }

    // Java Edition also doesn't show a dangling paragraph sign
    let end = output.strip_suffix(COLOR_ESCAPE).or_else(|| output.strip_suffix(RESET));
    if let Some(length) = end.map(str::len) {
        output.truncate(length);
    }
    output
}

/// Converts a component to Bedrock's legacy format
///
/// Ported from: `MessageTranslator.convertMessage(Component, String, boolean)`
pub(super) fn to_bedrock(component: &Node, locale: &str, leading_reset: bool) -> String {
    let Some(writer) = write(component, locale, LegacyWriter::default(), Some(NESTING_LIMIT)) else {
        return String::new();
    };
    adapt_to_bedrock(&writer.output, leading_reset)
}

/// Converts a component to Bedrock's legacy format without the colors of its styles
///
/// Ported from: `MessageTranslator.convertNoColorMessage(Component, String)`
pub(super) fn to_bedrock_without_colors(component: &Node, locale: &str) -> String {
    let writer = LegacyWriter { without_colors: true, ..LegacyWriter::default() };
    let legacy = write(component, locale, writer, Some(NESTING_LIMIT)).unwrap_or_default().output;
    // On Java a legacy color code also ends bold, italic and obfuscated text, Bedrock needs a reset for that
    let mut output = String::with_capacity(legacy.len());
    let mut chars = legacy.chars().peekable();
    while let Some(c) = chars.next() {
        if c == COLOR_ESCAPE && chars.peek().is_some_and(char::is_ascii_hexdigit) {
            output.push_str(RESET);
        }
        output.push(c);
    }
    output
}

/// Converts a component for a place where the Bedrock client puts its own format in front of it
///
/// Ported from: `MessageTranslator.convertMessageAfterClientStyle(Component, String, Style, Style)`
pub(super) fn to_bedrock_after(
    component: &Node,
    locale: &str,
    client: BedrockStyle,
    trailing: Option<BedrockStyle>,
) -> String {
    let writer = write(component, locale, BedrockStyleWriter::new(client), Some(NESTING_LIMIT));
    let Some(mut writer) = writer else { return String::new() };
    if let Some(style) = trailing {
        writer.switch_to(style);
    }
    writer.result()
}

/// Lets an output write a component, unless its components are nested too deep
fn write<O: Output>(component: &Node, locale: &str, output: O, nesting_limit: Option<usize>) -> Option<O> {
    let mut flattener = Flattener::new(locale, output, nesting_limit);
    if let Err(Stop::TooDeep) = flattener.flatten(component, 0, 0) {
        tracing::error!("Failed to parse message, its components are nested too deep");
        return None;
    }
    Some(flattener.output)
}

/// The text of a component without any style
///
/// Ported from: `MessageTranslator.convertToPlainText(Component, String)`
pub(super) fn to_plain_text(component: &Node, locale: &str) -> String {
    write(component, locale, String::new(), None).unwrap_or_default()
}

/// Converts a text in Java's legacy format to that of Bedrock
///
/// Ported from: `LegacyComponentSerializer.deserialize`
pub(super) fn legacy_to_bedrock(text: &str, leading_reset: bool) -> String {
    let mut output = LegacyWriter::default();
    if write_legacy(text, &mut output).is_err() {
        tracing::error!("Failed to parse message, it has too many decorations");
        return String::new();
    }
    adapt_to_bedrock(&output.output, leading_reset)
}

/// The text of a text in Java's legacy format, without any style
pub(super) fn legacy_to_plain_text(text: &str) -> String {
    let mut output = String::new();
    if write_legacy(text, &mut output).is_err() {
        tracing::error!("Failed to parse message, it has too many decorations");
        return String::new();
    }
    output
}

/// Writes the components that Java makes of a text in its legacy format. They are never built,
/// because a text with thousands of decorations is as many components in each other.
fn write_legacy(text: &str, output: &mut impl Output) -> Result<(), Stop> {
    let mut room = TextRoom::new();
    let (text, _) = room.fit(text);
    // An empty component is the parent of all parts
    output.push_style(&Fields::default());
    let mut part = LegacyPart::default();
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        rest = &rest[c.len_utf8()..];
        let format = if c == COLOR_ESCAPE { legacy_format(rest) } else { None };
        let Some((format, length)) = format else {
            part.text.push(c);
            continue;
        };
        rest = &rest[length..];
        // Every reset or color starts a new part. A decoration is added inside of it.
        match format {
            LegacyFormat::Reset => part.end(output)?,
            LegacyFormat::Color(color) => {
                part.end(output)?;
                part.style.insert("color", Node::String(color));
            }
            LegacyFormat::Decoration(decoration) => {
                if !part.text.is_empty() {
                    part.open(output)?;
                }
                part.style.insert(decoration, Node::Bool(true));
            }
        }
    }
    part.end(output)?;
    output.pop_style();
    Ok(())
}

/// Components in each other, each with one more decoration than the one around it
#[derive(Default)]
struct LegacyPart {
    /// How many of them are written, but not closed
    depth: usize,
    /// The next one
    style: Fields<'static>,
    text: String,
}

impl LegacyPart {
    /// Writes the next component, so that others go into it
    fn open(&mut self, output: &mut impl Output) -> Result<(), Stop> {
        if self.depth == MAX_DEPTH {
            return Err(Stop::TooDeep);
        }
        self.depth += 1;
        output.push_style(&std::mem::take(&mut self.style));
        output.text(&std::mem::take(&mut self.text));
        Ok(())
    }

    fn end(&mut self, output: &mut impl Output) -> Result<(), Stop> {
        self.open(output)?;
        for _ in 0..std::mem::take(&mut self.depth) {
            output.pop_style();
        }
        Ok(())
    }
}

enum LegacyFormat {
    Reset,
    Color(Cow<'static, str>),
    Decoration(&'static str),
}

/// The format of the text after a paragraph sign, and its length
fn legacy_format(text: &str) -> Option<(LegacyFormat, usize)> {
    const COLOR_NAMES: [&str; 16] = [
        "black",
        "dark_blue",
        "dark_green",
        "dark_aqua",
        "dark_red",
        "dark_purple",
        "gold",
        "gray",
        "dark_gray",
        "blue",
        "green",
        "aqua",
        "red",
        "light_purple",
        "yellow",
        "white",
    ];
    // Java also knows the others in upper case
    let code = text.chars().next().map(|code| if code == 'X' { code } else { code.to_ascii_lowercase() })?;
    let format = match code {
        'r' => LegacyFormat::Reset,
        'k' => LegacyFormat::Decoration("obfuscated"),
        'l' => LegacyFormat::Decoration("bold"),
        'm' => LegacyFormat::Decoration("strikethrough"),
        'n' => LegacyFormat::Decoration("underlined"),
        'o' => LegacyFormat::Decoration("italic"),
        '#' => {
            let digits = text.get(1..7).filter(|hex| hex.bytes().all(|c| c.is_ascii_hexdigit()))?;
            return Some((LegacyFormat::Color(format!("#{digits}").into()), 7));
        }
        // BungeeCord writes every digit of a color as a color of its own
        'x' => {
            let mut chars = text[1..].chars();
            let mut color = "#".to_string();
            for _ in 0..6 {
                chars.next().filter(|c| *c == COLOR_ESCAPE)?;
                color.push(chars.next().filter(char::is_ascii_hexdigit)?);
            }
            return Some((LegacyFormat::Color(color.into()), text.len() - chars.as_str().len()));
        }
        _ => LegacyFormat::Color(COLOR_NAMES[COLORS[..16].find(code)?].into()),
    };
    Some((format, 1))
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;
    use crate::translator::text_budget::growing_text;

    fn raw(json: &str) -> String {
        serde_json::from_str::<Value>(json).unwrap();
        to_bedrock(&Node::parse(json), "en_us", false)
    }

    #[test]
    fn styles_are_inherited_and_end_with_their_component() {
        assert_eq!(
            raw(r#"{"translate":"* %s %s","with":[{"text":"Steve","color":"red"},"waves"]}"#),
            "* §cSteve§r waves"
        );
        assert_eq!(
            raw(r#"{"text":"a","color":"gray","italic":true,"extra":[{"text":"b","italic":false},"c"]}"#),
            "§7§oa§r§7b§oc"
        );
        // The first component of a list is the parent
        assert_eq!(raw(r#"[{"text":"a","color":"red"},"b",{"text":"c","bold":true}]"#), "§cab§lc");
        // NBT has numbers instead of booleans, and empty keys
        assert_eq!(raw(r#"{"text":"","bold":1,"extra":[{"":"a"},{"":"b","bold":0}]}"#), "§la§rb");
    }

    #[test]
    fn strikethrough_and_underline_do_not_exist_on_bedrock() {
        assert_eq!(raw(r#"{"text":"a","underlined":true,"strikethrough":true}"#), "a");
        assert_eq!(raw(r#"["",{"text":"a","underlined":true,"color":"red"},"b"]"#), "§ca§rb");
        // They only end with a reset if there was another format before
        assert_eq!(raw(r#"["",{"text":"a","underlined":true},"b"]"#), "ab");
        assert_eq!(raw(r#"["",{"text":"a","color":"red","underlined":true},{"text":"b","color":"red"}]"#), "§cab");
        assert_eq!(legacy_to_bedrock("§mb§rT", false), "bT");
    }

    #[test]
    fn arguments_are_inserted_once() {
        let json = r#"{"translate":"%2$s %s%% %s %s %3$s","with":["%s","b"]}"#;
        assert_eq!(raw(json), "b %s%% b  ");
        assert_eq!(raw(r#"{"translate":"no.key","fallback":"<%s> %s","with":[5]}"#), "<5> {1}");
        assert_eq!(raw(r#"{"translate":"disconnect.timeout","with":[]}"#), "Connection timed out");
    }

    #[test]
    fn components_of_the_world() {
        assert_eq!(raw(r#"{"keybind":"key.jump"}"#), "key.jump");
        assert_eq!(raw(r#"{"score":{"name":"a","objective":"b","value":"7"},"extra":["!"]}"#), "!");
        assert_eq!(raw(r#"{"selector":"@p"}"#), "@p");
        assert_eq!(raw(r#"{"nbt":"Items","block":"~ ~ ~"}"#), "");
    }

    #[test]
    fn sprites_and_heads_are_described() {
        assert_eq!(raw(r#"{"sprite":"block/stone"}"#), "[block/stone]");
        assert_eq!(raw(r#"{"sprite":"minecraft:block/stone","atlas":"minecraft:blocks"}"#), "[block/stone]");
        assert_eq!(raw(r#"{"sprite":"a:b","atlas":"minecraft:gui","color":"red"}"#), "§c[a:b@gui]");
        assert_eq!(raw(r#"{"player":"Steve"}"#), "[Steve head]");
        assert_eq!(raw(r#"{"player":{"name":"Alex"},"hat":false}"#), "[Alex head]");
        assert_eq!(raw(r#"{"player":{}}"#), "[unknown player head]");
    }

    #[test]
    fn only_arguments_of_keys_have_a_nesting_limit() {
        let nest = |count, wrap: fn(Value) -> Value| (0..count).fold(Value::from("a"), |component, _| wrap(component));
        let convert = |component| to_bedrock(&Node::from(&component), "en_us", false);
        let argument = |inner| serde_json::json!({"translate": "%s", "with": [inner]});
        assert_eq!(convert(nest(30, argument)), "a");
        assert_eq!(convert(nest(31, argument)), "");
        let extra = |inner| serde_json::json!({"text": "", "extra": [inner]});
        assert_eq!(convert(nest(512, extra)), "a");
        assert_eq!(convert(nest(513, extra)), "");
    }

    #[test]
    fn new_lines_keep_the_format() {
        assert_eq!(adapt_to_bedrock("§cRed\nStill red", false), "§cRed\n§cStill red");
        assert_eq!(adapt_to_bedrock("§c§lBold\nboth", false), "§c§lBold\n§c§lboth");
        assert_eq!(adapt_to_bedrock("§l§oBoth\nkept", false), "§l§oBoth\n§l§okept");
        assert_eq!(adapt_to_bedrock("§cRed§rPlain\nplain", false), "§cRed§rPlain\nplain");
        assert_eq!(adapt_to_bedrock("§mRedstone\nred", false), "§mRedstone\n§mred");
        assert_eq!(adapt_to_bedrock("Plain\ntext", false), "Plain\ntext");
    }

    #[test]
    fn colors_reset_the_decorations() {
        assert_eq!(adapt_to_bedrock("§lBold§cRed\nred", false), "§lBold§r§cRed\n§cred");
    }

    #[test]
    fn resets_are_not_repeated() {
        assert_eq!(adapt_to_bedrock("a", true), "§ra");
        assert_eq!(adapt_to_bedrock("§r§ca", true), "§r§ca");
        assert_eq!(adapt_to_bedrock("a§r", true), "§ra");
        assert_eq!(adapt_to_bedrock("a§", false), "a");
        assert_eq!(adapt_to_bedrock("", true), "");
    }

    #[test]
    fn legacy_texts_become_components() {
        let convert = |text| legacy_to_bedrock(text, false);
        assert_eq!(convert("§cRed §lbold§r plain"), "§cRed §lbold§r plain");
        assert_eq!(convert("§lBold§cred"), "§lBold§r§cred");
        assert_eq!(convert("§mold §nformats"), "old formats");
        assert_eq!(convert("§x§F§F§5§5§5§5hex §#2CBAA8hex"), "§chex §r§shex");
        assert_eq!(convert("§zunknown §"), "§zunknown ");
        assert_eq!(convert("§A§LServer §X§F§F§5§5§5§5hex"), "§a§lServer §X§r§5hex");
        assert_eq!(legacy_to_plain_text("§cRed §lbold§r plain"), "Red bold plain");
    }

    #[test]
    fn decorations_end_before_the_stack_does() {
        let decorated = |count: usize| "§la".repeat(count);
        assert_eq!(legacy_to_bedrock(&decorated(512), false), format!("§l{}", "a".repeat(512)));
        // Java also gives up there
        assert_eq!(legacy_to_bedrock(&decorated(513), false), "");
        assert_eq!(legacy_to_plain_text(&decorated(1_000_000)), "");
        // Each color starts again
        let parts = "§ca§lb".repeat(4000);
        assert_eq!(legacy_to_plain_text(&parts).len(), 8000);
    }

    #[test]
    fn a_small_text_cannot_become_endless() {
        // Each level shows the next one twice
        let doubled = |levels: usize| {
            (0..levels).fold(
                Value::from("a"),
                |inner, _| serde_json::json!({"translate": "no.key", "fallback": "%1$s%1$s", "with": [inner]}),
            )
        };
        let to_plain_text = |component: &Value| to_plain_text(&component.into(), "en_us");
        let to_bedrock = |component: &Value| to_bedrock(&component.into(), "en_us", false);
        assert_eq!(to_plain_text(&doubled(10)), "a".repeat(1024));
        // A longer text is cut off
        for text in [to_bedrock(&doubled(45)), to_plain_text(&doubled(45))] {
            assert!((3000..=64 * 1024).contains(&text.len()) && text.chars().all(|c| c == 'a'), "{}", text.len());
        }
        // Every line gets the formats again
        for text in [
            to_bedrock(&growing_text(6)),
            to_bedrock_without_colors(&(&growing_text(6)).into(), "en_us"),
            to_bedrock_after(&(&growing_text(6)).into(), "en_us", BedrockStyle::default(), None),
            to_plain_text(&growing_text(12)),
            legacy_to_bedrock(&format!("§c§l§o§k{}", "\n".repeat(100_000)), false),
            legacy_to_plain_text(&"a".repeat(100_000)),
        ] {
            assert!((3000..70_000).contains(&text.len()), "{}", text.len());
        }
        // What shows nothing also takes time
        for inner in [
            serde_json::json!({"translate": "no.key", "fallback": "%0$s".repeat(16_000)}),
            serde_json::json!({"text": "", "color": format!("#{}", "0".repeat(60_000))}),
        ] {
            let started = std::time::Instant::now();
            let text = (0..45).fold(
                inner,
                |inner, _| serde_json::json!({"translate": "no.key", "fallback": "%1$s%1$s", "with": [inner]}),
            );
            assert_eq!(to_bedrock(&text), "");
            assert!(started.elapsed() < std::time::Duration::from_secs(5), "{:?}", started.elapsed());
        }
        // The same without a fallback, and a long argument that is shown often
        let keys =
            (0..25).fold(Value::from("a"), |inner, _| serde_json::json!({"translate": "%1$s%1$s", "with": [inner]}));
        let text = to_bedrock(&keys);
        assert!((3000..=64 * 1024).contains(&text.len()) && text.chars().all(|c| c == 'a'), "{}", text.len());
        let often = serde_json::json!({
            "translate": "no.key", "fallback": "%1$s".repeat(100_000), "with": ["a".repeat(100_000)],
        });
        assert_eq!(to_plain_text(&often), "");
    }

    #[test]
    fn plain_text_has_no_formats() {
        assert_eq!(to_plain_text(&Node::parse(r#"{"text":"a","color":"red","extra":["b"]}"#), "en_us"), "ab");
    }
}
