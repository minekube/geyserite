//! The style-aware conversion of text components to Bedrock's legacy format
//!
//! Ported from: org/geysermc/geyser/translator/text/MessageTranslator.java
//! Ported from: org/geysermc/geyser/text/MinecraftTranslationRegistry.java
//!
//! Java renders translations into an Adventure component, which Adventure's
//! `LegacyComponentSerializer` writes with Bedrock's formats. A component is flattened into
//! [`Run`]s of text with the style they inherit here, which are written the same way.

use serde_json::Value;

use crate::text::MinecraftLocale;
use crate::translator::text::{color_to_code, COLOR_ESCAPE, RESET};

/// The colors of Bedrock. Unlike Java it has no strikethrough and underline, `m` and `n` are colors.
const COLORS: &str = "0123456789abcdefghijmnpqstuv";

/// Obfuscated, bold and italic. More than one can be active at once.
const DECORATIONS: &str = "klo";

const NESTING_LIMIT: usize = 30;

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
struct Style {
    color: Option<char>,
    /// Whether each of [`DECORATIONS`] is active
    decorations: [bool; 3],
}

impl Style {
    /// This style with everything that a component sets itself
    fn with(mut self, component: &serde_json::Map<String, Value>) -> Self {
        if let Some(color) = component.get("color").and_then(Value::as_str).and_then(color_to_code) {
            self.color = Some(color);
        }
        let keys = ["obfuscated", "bold", "italic"];
        for (active, key) in self.decorations.iter_mut().zip(keys) {
            match component.get(key) {
                Some(Value::Bool(value)) => *active = *value,
                // NBT doesn't have booleans
                Some(Value::Number(value)) => *active = value.as_f64() != Some(0.0),
                _ => {}
            }
        }
        self
    }
}

/// A text with the style it's shown in
#[derive(Debug)]
struct Run {
    text: String,
    style: Style,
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

struct Flattener<'a> {
    locale: &'a str,
    runs: Vec<Run>,
}

impl Flattener<'_> {
    fn push(&mut self, text: &str, style: Style) {
        if !text.is_empty() {
            self.runs.push(Run { text: text.to_string(), style });
        }
    }

    fn flatten(&mut self, component: &Value, style: Style, depth: usize) {
        if depth > NESTING_LIMIT {
            return;
        }
        match component {
            Value::String(text) => self.push(text, style),
            Value::Number(number) => self.push(&number.to_string(), style),
            Value::Bool(value) => self.push(&value.to_string(), style),
            Value::Null => {}
            // The first one is the parent of the others
            Value::Array(components) => {
                let Some((first, others)) = components.split_first() else { return };
                self.flatten(first, style, depth);
                let style = first.as_object().map_or(style, |first| style.with(first));
                for component in others {
                    self.flatten(component, style, depth + 1);
                }
            }
            Value::Object(component) => {
                let style = style.with(component);
                self.content(component, style, depth);
                match component.get("extra") {
                    Some(Value::Array(extra)) => {
                        for component in extra {
                            self.flatten(component, style, depth + 1);
                        }
                    }
                    Some(extra) => self.flatten(extra, style, depth + 1),
                    None => {}
                }
            }
        }
    }

    /// What a component shows itself, without its `extra`
    fn content(&mut self, component: &serde_json::Map<String, Value>, style: Style, depth: usize) {
        // Lists in NBT have texts as a component with an empty key
        for key in ["text", ""] {
            if let Some(text) = component.get(key) {
                return self.flatten(text, style, depth + 1);
            }
        }
        if let Some(key) = component.get("translate").and_then(Value::as_str) {
            let arguments = match component.get("with") {
                Some(Value::Array(arguments)) => arguments.as_slice(),
                Some(argument) => std::slice::from_ref(argument),
                None => &[],
            };
            let fallback = component.get("fallback").and_then(Value::as_str);
            return self.translation(key, fallback, arguments, style, depth);
        }
        let score = component.get("score").and_then(|score| score.get("value"));
        let text = score.or_else(|| component.get("keybind")).or_else(|| component.get("selector"));
        if let Some(text) = text.and_then(Value::as_str) {
            self.push(text, style);
        }
    }

    fn translation(&mut self, key: &str, fallback: Option<&str>, arguments: &[Value], style: Style, depth: usize) {
        let translated = MinecraftLocale::get_locale_string_if_present(key, self.locale)
            .or_else(|| fallback.map(str::to_string))
            .or_else(|| builtin_translation(key).map(str::to_string));
        // Without a translation the key is the pattern
        for part in split_arguments(translated.as_deref().unwrap_or(key)) {
            match part {
                Part::Text(text) => self.push(text, style),
                Part::Argument(index) => match arguments.get(index) {
                    Some(argument) => self.flatten(argument, style, depth + 1),
                    // `MessageFormat` keeps the placeholder of an argument that doesn't exist
                    None if translated.is_some() && index != usize::MAX => {
                        self.push(&format!("{{{index}}}"), style)
                    }
                    None => {}
                },
            }
        }
    }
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

fn flatten(component: &Value, locale: &str) -> Vec<Run> {
    let mut flattener = Flattener { locale, runs: Vec::new() };
    flattener.flatten(component, Style::default(), 0);
    flattener.runs
}

fn push_code(output: &mut String, code: char) {
    output.push(COLOR_ESCAPE);
    output.push(code);
}

/// Writes texts in Java's legacy format, where a color also resets the decorations
///
/// Ported from: `LegacyComponentSerializerImpl.Cereal`
fn serialize(runs: &[Run]) -> String {
    let mut output = String::new();
    let mut current = Style::default();
    for Run { text, style } in runs {
        let removed = current.decorations.iter().zip(style.decorations).any(|(old, new)| *old && !new);
        // There is no way to undo a single decoration
        if style.color != current.color || removed {
            push_code(&mut output, style.color.unwrap_or('r'));
            current = Style { color: style.color, ..Style::default() };
        }
        for (index, code) in DECORATIONS.chars().enumerate() {
            if style.decorations[index] && !current.decorations[index] {
                push_code(&mut output, code);
            }
        }
        current = *style;
        output.push_str(text);
    }
    output
}

/// Adapts Java's legacy format to Bedrock, where a color doesn't reset the decorations but a new
/// line resets everything.
fn adapt_to_bedrock(legacy: &str, leading_reset: bool) -> String {
    let mut output = String::with_capacity(legacy.len() + 2);
    if leading_reset {
        output.push_str(RESET);
    }
    let mut applied = Style::default();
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
        if !last_was_reset && COLORS.contains(code) && applied != Style::default() {
            output.push_str(RESET);
        }
        push_code(&mut output, code);
        last_was_reset = code == 'r';

        if code == 'r' {
            applied = Style::default();
        } else if COLORS.contains(code) {
            applied = Style { color: Some(code), ..Style::default() };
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
pub(super) fn to_bedrock(component: &Value, locale: &str, leading_reset: bool) -> String {
    adapt_to_bedrock(&serialize(&flatten(component, locale)), leading_reset)
}

/// The text of a component without any style
///
/// Ported from: `MessageTranslator.convertToPlainText(Component, String)`
pub(super) fn to_plain_text(component: &Value, locale: &str) -> String {
    flatten(component, locale).into_iter().map(|run| run.text).collect()
}

/// Converts a text in Java's legacy format to a component
///
/// Ported from: `LegacyComponentSerializer.deserialize`
pub(super) fn from_legacy(text: &str) -> Value {
    let mut components = vec![Value::String(String::new())];
    let mut style = serde_json::Map::new();
    let mut current = String::new();
    let mut finish = |current: &mut String, style: &serde_json::Map<String, Value>| {
        if !current.is_empty() {
            let mut component = style.clone();
            component.insert("text".to_string(), std::mem::take(current).into());
            components.push(component.into());
        }
    };

    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        rest = &rest[c.len_utf8()..];
        let format = if c == COLOR_ESCAPE { legacy_format(rest) } else { None };
        let Some((format, length)) = format else {
            current.push(c);
            continue;
        };
        finish(&mut current, &style);
        rest = &rest[length..];
        match format {
            LegacyFormat::Reset => style.clear(),
            LegacyFormat::Color(color) => {
                style.clear();
                style.insert("color".to_string(), color.into());
            }
            LegacyFormat::Decoration(decoration) => {
                style.insert(decoration.to_string(), true.into());
            }
        }
    }
    finish(&mut current, &style);
    components.into()
}

enum LegacyFormat {
    Reset,
    Color(String),
    Decoration(&'static str),
}

/// The format of the text after a paragraph sign, and its length
fn legacy_format(text: &str) -> Option<(LegacyFormat, usize)> {
    const COLOR_NAMES: [&str; 16] = [
        "black", "dark_blue", "dark_green", "dark_aqua", "dark_red", "dark_purple", "gold", "gray",
        "dark_gray", "blue", "green", "aqua", "red", "light_purple", "yellow", "white",
    ];
    let code = text.chars().next()?;
    let format = match code {
        'r' => LegacyFormat::Reset,
        'k' => LegacyFormat::Decoration("obfuscated"),
        'l' => LegacyFormat::Decoration("bold"),
        'm' => LegacyFormat::Decoration("strikethrough"),
        'n' => LegacyFormat::Decoration("underlined"),
        'o' => LegacyFormat::Decoration("italic"),
        '#' => {
            let digits = text.get(1..7).filter(|hex| hex.bytes().all(|c| c.is_ascii_hexdigit()))?;
            return Some((LegacyFormat::Color(format!("#{digits}")), 7));
        }
        // BungeeCord writes every digit of a color as a color of its own
        'x' => {
            let mut chars = text[1..].chars();
            let mut color = "#".to_string();
            for _ in 0..6 {
                chars.next().filter(|c| *c == COLOR_ESCAPE)?;
                color.push(chars.next().filter(char::is_ascii_hexdigit)?);
            }
            return Some((LegacyFormat::Color(color), text.len() - chars.as_str().len()));
        }
        _ => LegacyFormat::Color(COLOR_NAMES[COLORS[..16].find(code)?].to_string()),
    };
    Some((format, 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(json: &str) -> String {
        to_bedrock(&serde_json::from_str(json).unwrap(), "en_us", false)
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
        assert_eq!(raw(r#"{"score":{"name":"a","objective":"b","value":"7"}}"#), "7");
        assert_eq!(raw(r#"{"selector":"@p"}"#), "@p");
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
        let convert = |text| to_bedrock(&from_legacy(text), "en_us", false);
        assert_eq!(convert("§cRed §lbold§r plain"), "§cRed §lbold§r plain");
        assert_eq!(convert("§lBold§cred"), "§lBold§r§cred");
        assert_eq!(convert("§mold §nformats"), "old formats");
        assert_eq!(convert("§x§F§F§5§5§5§5hex §#2CBAA8hex"), "§chex §r§shex");
        assert_eq!(convert("§zunknown §"), "§zunknown ");
    }

    #[test]
    fn plain_text_has_no_formats() {
        let json = serde_json::from_str(r#"{"text":"a","color":"red","extra":["b"]}"#).unwrap();
        assert_eq!(to_plain_text(&json, "en_us"), "ab");
    }
}
