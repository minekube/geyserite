//! Message translation utilities
//!
//! Ported from: org/geysermc/geyser/translator/text/MessageTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/text/MessageTranslator.java
//!
//! Provides utilities for translating and processing chat messages
//! between Bedrock and Java Edition formats.

use crate::session::GeyserSession;
use crate::text::MinecraftLocale;

/// Minecraft color code escape character (section sign)
pub const COLOR_ESCAPE: char = '\u{00A7}';

/// Maximum message length allowed
pub const MAX_MESSAGE_LENGTH: usize = 256;

/// Reset format code
pub const RESET: &str = "\u{00A7}r";

/// Convert a message Component to a Bedrock-compatible string
///
/// Based on Java's `MessageTranslator.convertMessage(Component, String locale)`.
///
/// Handles:
/// - Plain text strings
/// - JSON text components with "text" field
/// - JSON text components with "translate" key
/// - Nested "extra" components
/// - Basic color formatting
///
/// Handles:
/// - Text components with formatting
/// - Translatable components with arguments
/// - Nested components (extra array)
/// - Score, selector, keybind, and nbt components (basic handling)
pub fn convert_message(message: &str, locale: &str) -> String {
    if message.is_empty() {
        return " ".to_string();
    }

    // If it looks like JSON, try to parse it. A leading `"` is included alongside
    // `{`/`[` because `NbtComponentSerializer.tagComponentToJson` (MCProtocolLib) can
    // legitimately produce a bare JSON string literal for a component whose NBT root
    // is a raw TAG_String rather than a compound (e.g. some legacy-format text
    // components) - without this, that quoted literal would fall through to the
    // "plain text" branch below and display with its surrounding quote characters
    // still attached.
    if message.starts_with('{') || message.starts_with('[') || message.starts_with('"') {
        if let Some(parsed) = parse_json_component(message, locale) {
            return parsed;
        }
    }

    // Otherwise treat as plain text or legacy format
    message.to_string()
}

/// Parse a JSON text component and convert to Bedrock legacy format
///
/// Handles the common component formats:
/// - {"text": "Hello"}
/// - {"translate": "key", "with": [...]}
/// - {"text": "Hello", "extra": [...]}
/// - {"color": "red", "text": "Hello"}
fn parse_json_component(json: &str, locale: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(json).ok()?;
    Some(restore_formatting_after_newlines(&component_to_string(&value, locale)))
}

/// Bedrock legacy color codes, indexed 0-15 (matches `TextColor`'s 16 named colors).
const BEDROCK_COLORS: &str = "0123456789abcdef";

/// Bedrock legacy decoration codes: obfuscated, bold, strikethrough, underline, italic.
/// Unlike colors, more than one can be active at once.
const BEDROCK_DECORATIONS: &str = "klmno";

/// Re-applies active color/decoration formatting after every embedded newline, and strips a
/// dangling trailing paragraph sign or reset.
///
/// Ported from: `MessageTranslator`'s `appliedFormatting`/`setFormattingFlag`/
/// `applyFormattingFlags` (GeyserMC/Geyser@91c8aa7e3, "Optimized message translation", #6562).
///
/// Java builds this incrementally while serializing an Adventure `Component` through a
/// `LegacyComponentSerializer`; this port instead builds the legacy string directly from JSON
/// component fields (see `component_to_string`), so the equivalent fix is applied here as a
/// single post-processing pass over the finished string instead of being threaded through the
/// recursive builder - same end result (Bedrock resets ALL formatting on `\n`, unlike Java, so
/// whatever was active must be re-emitted right after each one), adapted to this port's
/// architecture rather than a literal line-for-line port.
fn restore_formatting_after_newlines(legacy: &str) -> String {
    let mut output = String::with_capacity(legacy.len());
    let mut applied: u32 = 0;

    let mut chars = legacy.chars();
    while let Some(c) = chars.next() {
        if c == COLOR_ESCAPE {
            match chars.next() {
                Some(next) => {
                    output.push(c);
                    output.push(next);
                    applied = apply_formatting_flag(applied, next);
                }
                // Dangling escape at the very end of the string - drop it, matching Java's
                // explicit trailing-BASE removal.
                None => {}
            }
            continue;
        }

        output.push(c);
        if c == '\n' && applied != 0 {
            apply_formatting_flags(applied, &mut output);
        }
    }

    if output.ends_with(RESET) {
        output.truncate(output.len() - RESET.len());
    }

    output
}

/// Updates the active-formatting bitset for one legacy format character. Colors (bits
/// `0..BEDROCK_COLORS.len()`) replace the whole bitset, since setting a color resets all prior
/// formatting on Java Edition too; decorations (higher bits) accumulate, since several can be
/// active at once; `r` (reset) clears everything; an unrecognized code is ignored.
fn apply_formatting_flag(flags: u32, format: char) -> u32 {
    if format == 'r' {
        return 0;
    }
    if let Some(index) = BEDROCK_COLORS.find(format) {
        return 1 << index;
    }
    if let Some(index) = BEDROCK_DECORATIONS.find(format) {
        return flags | (1 << (BEDROCK_COLORS.len() + index));
    }
    flags
}

/// Emits the legacy format codes for every bit set in `flags`, in color-then-decoration order.
fn apply_formatting_flags(flags: u32, output: &mut String) {
    for (i, code) in BEDROCK_COLORS.chars().enumerate() {
        if flags & (1 << i) != 0 {
            output.push(COLOR_ESCAPE);
            output.push(code);
        }
    }
    for (i, code) in BEDROCK_DECORATIONS.chars().enumerate() {
        if flags & (1 << (BEDROCK_COLORS.len() + i)) != 0 {
            output.push(COLOR_ESCAPE);
            output.push(code);
        }
    }
}

/// Convert a JSON value representing a text component to a string
fn component_to_string(value: &serde_json::Value, locale: &str) -> String {
    match value {
        // Plain string literal
        serde_json::Value::String(s) => s.clone(),

        // Array of components - join them
        serde_json::Value::Array(arr) => {
            let mut result = String::new();
            for item in arr {
                result.push_str(&component_to_string(item, locale));
            }
            result
        }

        // Object with text/translate fields
        serde_json::Value::Object(obj) => {
            let mut result = String::new();

            // Apply color formatting if present
            if let Some(serde_json::Value::String(color)) = obj.get("color") {
                if let Some(code) = color_to_code(color) {
                    result.push_str(RESET);
                    result.push(COLOR_ESCAPE);
                    result.push(code);
                }
            }

            // Apply other formatting
            if obj.get("bold") == Some(&serde_json::Value::Bool(true)) {
                result.push(COLOR_ESCAPE);
                result.push('l');
            }
            if obj.get("italic") == Some(&serde_json::Value::Bool(true)) {
                result.push(COLOR_ESCAPE);
                result.push('o');
            }
            if obj.get("obfuscated") == Some(&serde_json::Value::Bool(true)) {
                result.push(COLOR_ESCAPE);
                result.push('k');
            }
            if obj.get("strikethrough") == Some(&serde_json::Value::Bool(true)) {
                result.push(COLOR_ESCAPE);
                result.push('m');
            }
            if obj.get("underlined") == Some(&serde_json::Value::Bool(true)) {
                result.push(COLOR_ESCAPE);
                result.push('n');
            }

            // Extract text content
            if let Some(serde_json::Value::String(text)) = obj.get("text") {
                result.push_str(text);
            } else if let Some(serde_json::Value::String(key)) = obj.get("translate") {
                // Handle translatable components - look up from MinecraftLocale
                // and substitute "with" arguments, falling back to explicit "fallback" if provided
                if let Some(serde_json::Value::String(fallback)) = obj.get("fallback") {
                    // Explicit fallback takes priority (used when server knows translation may be missing)
                    result.push_str(fallback);
                } else {
                    // Look up translation from MinecraftLocale with argument substitution
                    let formatted = format_translate_key(key, obj.get("with"), locale);
                    result.push_str(&formatted);
                }
            }

            // Handle "extra" array (additional components)
            if let Some(serde_json::Value::Array(extra)) = obj.get("extra") {
                for item in extra {
                    result.push_str(&component_to_string(item, locale));
                }
            }

            result
        }

        // Other types - convert to string
        serde_json::Value::Number(n) => n.to_string(),
        serde_json::Value::Bool(b) => b.to_string(),
        serde_json::Value::Null => String::new(),
    }
}

/// Format a translation key with arguments
///
/// Handles patterns like "disconnect.timeout" -> "Connection timed out"
/// or "commands.message.display.incoming" with %s format specifiers
fn format_translate_key(key: &str, with: Option<&serde_json::Value>, locale: &str) -> String {
    // First try to get from the loaded Minecraft locale
    let base_text = if let Some(translated) = MinecraftLocale::get_locale_string_if_present(key, locale) {
        translated
    } else {
        // Fall back to common hardcoded keys for critical messages
        // (useful when locale files haven't been loaded yet)
        match key {
            // Disconnect messages
            "disconnect.timeout" => "Connection timed out".to_string(),
            "disconnect.endOfStream" => "End of stream".to_string(),
            "disconnect.overflow" => "Buffer overflow".to_string(),
            "disconnect.genericReason" => "Disconnected".to_string(),
            "disconnect.loginFailed" => "Login failed".to_string(),
            "disconnect.kicked" => "Kicked by an operator".to_string(),
            "disconnect.disconnected" => "Disconnected".to_string(),
            "multiplayer.disconnect.banned" => "You are banned from this server".to_string(),
            "multiplayer.disconnect.kicked" => "Kicked by an operator".to_string(),
            "multiplayer.disconnect.flying" => "Flying is not enabled on this server".to_string(),
            "multiplayer.disconnect.invalid_entity_attacked" => "Attacking an invalid entity".to_string(),
            "multiplayer.disconnect.server_shutdown" => "Server closed".to_string(),
            "multiplayer.disconnect.not_whitelisted" => "You are not whitelisted on this server".to_string(),
            "multiplayer.disconnect.server_full" => "The server is full!".to_string(),
            "multiplayer.disconnect.outdated_client" => "Outdated client!".to_string(),
            "multiplayer.disconnect.outdated_server" => "Outdated server!".to_string(),
            "multiplayer.disconnect.incompatible" => "Incompatible client!".to_string(),
            "multiplayer.disconnect.duplicate_login" => "You logged in from another location".to_string(),

            // Death messages
            "death.attack.player" => "%s was slain by %s".to_string(),
            "death.attack.mob" => "%s was slain by %s".to_string(),
            "death.attack.arrow" => "%s was shot by %s".to_string(),
            "death.attack.explosion" => "%s was blown up by %s".to_string(),
            "death.attack.explosion.player" => "%s was blown up by %s".to_string(),
            "death.attack.fall" => "%s hit the ground too hard".to_string(),
            "death.attack.outOfWorld" => "%s fell out of the world".to_string(),
            "death.attack.drown" => "%s drowned".to_string(),
            "death.attack.lava" => "%s tried to swim in lava".to_string(),
            "death.attack.onFire" => "%s burned to death".to_string(),
            "death.attack.inFire" => "%s went up in flames".to_string(),
            "death.attack.starve" => "%s starved to death".to_string(),
            "death.attack.cactus" => "%s was pricked to death".to_string(),
            "death.attack.generic" => "%s died".to_string(),
            "death.fell.accident.generic" => "%s fell from a high place".to_string(),

            // Chat messages
            "chat.type.text" => "<%s> %s".to_string(),
            "chat.type.announcement" => "[%s] %s".to_string(),
            "chat.type.emote" => "* %s %s".to_string(),
            "commands.message.display.incoming" => "%s whispers to you: %s".to_string(),
            "commands.message.display.outgoing" => "You whisper to %s: %s".to_string(),
            "sleep.skipping_night" => "Sleeping through the night".to_string(),

            // Game events
            "multiplayer.player.joined" => "%s joined the game".to_string(),
            "multiplayer.player.left" => "%s left the game".to_string(),

            // If not found, use the key itself
            _ => key.to_string(),
        }
    };

    // If we have "with" arguments, substitute them
    if let Some(serde_json::Value::Array(args)) = with {
        let mut result = base_text;
        for (i, arg) in args.iter().enumerate() {
            let arg_str = component_to_string(arg, locale);
            // Replace %s or %1$s style format specifiers
            result = result.replacen("%s", &arg_str, 1);
            let indexed = format!("%{}$s", i + 1);
            result = result.replace(&indexed, &arg_str);
        }
        result
    } else {
        base_text
    }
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

/// Parse a `"#RRGGBB"` hex color string into RGB components.
fn parse_hex_color(color: &str) -> Option<(u8, u8, u8)> {
    let digits = color.strip_prefix('#')?;
    if digits.len() != 6 || !digits.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let r = u8::from_str_radix(&digits[0..2], 16).ok()?;
    let g = u8::from_str_radix(&digits[2..4], 16).ok()?;
    let b = u8::from_str_radix(&digits[4..6], 16).ok()?;
    Some((r, g, b))
}

/// Convert a color name (or `#RRGGBB` hex color) to a Bedrock legacy formatting code.
///
/// Named vanilla colors map directly to their standard `§0`-`§f` code. Arbitrary hex/RGB
/// colors (used by text components since Minecraft 1.16) do not render as true RGB on
/// Bedrock - instead they're converted to the nearest color in [`COLOR_PALETTE`], which
/// includes the 16 standard colors plus Bedrock's material-themed colors (Diamond, Lapis,
/// Amethyst, Resin, etc). This matches Java's `MessageTranslator`, which serializes with
/// `LegacyComponentSerializer.legacySection()` (hex colors disabled) and so always falls
/// back to `TextColor.nearestColorTo` for non-named colors.
///
/// Ported from: `org.geysermc.geyser.translator.text.MessageTranslator` (formats list) and
/// `net.kyori.adventure.text.serializer.legacy.LegacyComponentSerializerImpl.toLegacyCode`
pub(crate) fn color_to_code(color: &str) -> Option<char> {
    match color.to_lowercase().as_str() {
        "black" => Some('0'),
        "dark_blue" => Some('1'),
        "dark_green" => Some('2'),
        "dark_aqua" => Some('3'),
        "dark_red" => Some('4'),
        "dark_purple" => Some('5'),
        "gold" => Some('6'),
        "gray" => Some('7'),
        "dark_gray" => Some('8'),
        "blue" => Some('9'),
        "green" => Some('a'),
        "aqua" => Some('b'),
        "red" => Some('c'),
        "light_purple" => Some('d'),
        "yellow" => Some('e'),
        "white" => Some('f'),
        _ => {
            // Handle hex colors like "#RRGGBB" - Bedrock doesn't support true RGB text
            // colors, so map to the nearest color in the full palette (standard + material).
            let (r, g, b) = parse_hex_color(color)?;
            Some(nearest_palette_char(r, g, b))
        }
    }
}

/// Convert a Java message to the legacy format ready for bedrock, for use in item tooltips (a
/// gray color is applied).
///
/// Ported from: `MessageTranslator.convertMessageForTooltip(Component, String)`:
/// `RESET + ChatColor.GRAY + convertMessageRaw(message, locale)`. `convertMessageRaw` is
/// `convertMessage(message, locale, false)` - the same legacy-serialization pipeline as
/// [`convert_message`], just without a leading reset (since one is prepended here instead).
/// Approximated here via [`convert_message`] (this crate's existing, tested `Component`-JSON ->
/// Bedrock-legacy conversion), which does not implement Java's full reset-collapsing/duplicate-
/// reset-removal pipeline - for the flat (non-nested, no embedded resets) components this is
/// used for (instrument descriptions), the two are equivalent.
pub fn convert_message_for_tooltip(message: &str, locale: &str) -> String {
    format!(
        "{}{}{}",
        RESET,
        crate::text::chat_color::GRAY,
        convert_message(message, locale)
    )
}

/// Convert a JSON message leniently - handles both JSON and plain text
///
/// This is more forgiving than `convert_message` - if JSON parsing fails,
/// it treats the input as legacy formatted text.
pub fn convert_message_lenient(message: &str, locale: &str) -> String {
    if message.is_empty() {
        return String::new();
    }

    // Try JSON parsing first
    if message.starts_with('{') || message.starts_with('[') {
        if let Some(parsed) = parse_json_component(message, locale) {
            return parsed;
        }
    }

    // Fall back to treating as legacy text
    // If it starts with reset code that got lost, re-add it
    if message.starts_with(RESET) {
        message.to_string()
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

/// Check if a message is too long for chat
///
/// Returns true if the message exceeds the maximum allowed length.
/// If too long, sends a localized warning message to the player.
///
/// Based on Java's MessageTranslator.isTooLong() which uses:
/// GeyserLocale.getPlayerLocaleString("geyser.chat.too_long", session.locale())
///
/// Java Geyser uses GeyserLocale.getPlayerLocaleString("geyser.chat.too_long", session.locale())
/// for proper localization. Uses English message as the warning text.
pub fn is_too_long(message: &str, session: &GeyserSession) -> bool {
    if message.len() > MAX_MESSAGE_LENGTH {
        // GeyserLocale.getPlayerLocaleString() returns localized message from language files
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

/// Message translator namespace for static methods
pub struct MessageTranslator;

impl MessageTranslator {
    /// Deserialize an NbtMap with a description text component (usually provided from a registry)
    /// into a Bedrock-formatted string.
    ///
    /// Ported from: MessageTranslator.deserializeDescription(GeyserSession, NbtMap)
    pub fn deserialize_description(session: &GeyserSession, tag: &nbtx::Value) -> String {
        if let nbtx::Value::Compound(map) = tag {
            if let Some(description) = map.get("description") {
                let component = Self::component_from_nbt_tag(description);
                return convert_message(&component, &session.locale());
            }
        }
        String::new()
    }

    /// Convert an optional NBT text component tag to a Bedrock-formatted string.
    ///
    /// Ported from: MessageTranslator.convertFromNullableNbtTag(Optional<GeyserSession>, Object)
    pub fn convert_from_nullable_nbt_tag(session: &GeyserSession, tag: Option<&nbtx::Value>) -> Option<String> {
        tag.map(|value| {
            let component = Self::component_from_nbt_tag(value);
            convert_message(&component, &session.locale())
        })
    }

    /// Convert an NBT tag to a component string representation
    ///
    /// Handles:
    /// - String: used directly
    /// - Compound: converted to JSON for component parsing
    /// - List: converted to JSON array
    pub(crate) fn component_from_nbt_tag(value: &nbtx::Value) -> String {
        match value {
            nbtx::Value::String(s) => s.clone(),
            nbtx::Value::Compound(map) => {
                // Convert compound to JSON object format
                let mut obj = serde_json::Map::new();
                for (key, val) in map {
                    if let Some(json_val) = Self::nbt_to_json(val) {
                        obj.insert(key.clone(), json_val);
                    }
                }
                serde_json::Value::Object(obj).to_string()
            }
            nbtx::Value::List(list) => {
                // Convert list to JSON array format
                let arr: Vec<serde_json::Value> = list
                    .iter()
                    .filter_map(Self::nbt_to_json)
                    .collect();
                serde_json::Value::Array(arr).to_string()
            }
            _ => String::new(),
        }
    }

    /// Convert an NBT value to a JSON value for component parsing
    pub(crate) fn nbt_to_json(value: &nbtx::Value) -> Option<serde_json::Value> {
        match value {
            nbtx::Value::String(s) => Some(serde_json::Value::String(s.clone())),
            nbtx::Value::Byte(b) => Some(serde_json::Value::Number((*b as i64).into())),
            nbtx::Value::Short(s) => Some(serde_json::Value::Number((*s as i64).into())),
            nbtx::Value::Int(i) => Some(serde_json::Value::Number((*i as i64).into())),
            nbtx::Value::Long(l) => Some(serde_json::Value::Number((*l).into())),
            nbtx::Value::Float(f) => serde_json::Number::from_f64(*f as f64)
                .map(serde_json::Value::Number),
            nbtx::Value::Double(d) => serde_json::Number::from_f64(*d)
                .map(serde_json::Value::Number),
            nbtx::Value::Compound(map) => {
                let mut obj = serde_json::Map::new();
                for (key, val) in map {
                    if let Some(json_val) = Self::nbt_to_json(val) {
                        obj.insert(key.clone(), json_val);
                    }
                }
                Some(serde_json::Value::Object(obj))
            }
            nbtx::Value::List(list) => {
                let arr: Vec<serde_json::Value> = list
                    .iter()
                    .filter_map(Self::nbt_to_json)
                    .collect();
                Some(serde_json::Value::Array(arr))
            }
            nbtx::Value::ByteArray(arr) => {
                let values: Vec<serde_json::Value> = arr.iter()
                    .map(|b| serde_json::Value::Number((*b as i64).into()))
                    .collect();
                Some(serde_json::Value::Array(values))
            }
            nbtx::Value::IntArray(arr) => {
                let values: Vec<serde_json::Value> = arr.iter()
                    .map(|i| serde_json::Value::Number((*i as i64).into()))
                    .collect();
                Some(serde_json::Value::Array(values))
            }
            nbtx::Value::LongArray(arr) => {
                let values: Vec<serde_json::Value> = arr.iter()
                    .map(|l| serde_json::Value::Number((*l).into()))
                    .collect();
                Some(serde_json::Value::Array(values))
            }
        }
    }

    /// Convert an NBT value (JSON component) to Bedrock string format
    ///
    /// Used for sign text and other places where messages are stored in NBT.
    pub fn convert_message_to_bedrock(value: &nbtx::Value) -> String {
        match value {
            nbtx::Value::String(s) => {
                // Try to parse as JSON, fallback to plain string
                if s.starts_with('{') || s.starts_with('[') || s.starts_with('"') {
                    Self::convert_json_to_bedrock(s)
                } else {
                    s.clone()
                }
            }
            nbtx::Value::Compound(map) => {
                // Extract text from compound
                if let Some(nbtx::Value::String(text)) = map.get("text") {
                    let mut result = text.clone();
                    // Handle extra if present
                    if let Some(nbtx::Value::List(extra)) = map.get("extra") {
                        for item in extra {
                            result.push_str(&Self::convert_message_to_bedrock(item));
                        }
                    }
                    result
                } else {
                    String::new()
                }
            }
            nbtx::Value::List(list) => {
                let mut result = String::new();
                for item in list {
                    result.push_str(&Self::convert_message_to_bedrock(item));
                }
                result
            }
            _ => String::new(),
        }
    }

    /// Convert a JSON string to Bedrock format
    pub fn convert_json_to_bedrock(json: &str) -> String {
        // Handle quoted strings like "\"text\""
        if json.starts_with('"') && json.ends_with('"') && json.len() >= 2 {
            // Try to unescape the JSON string
            if let Ok(serde_json::Value::String(s)) = serde_json::from_str::<serde_json::Value>(json) {
                return s;
            }
        }

        // Use the existing convert_message function
        convert_message(json, "en_US")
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
        assert_eq!(convert_message("Hello World", "en_US"), "Hello World");
        assert_eq!(convert_message("", "en_US"), " "); // Empty becomes space
    }

    #[test]
    fn test_convert_message_json_text_component() {
        // Simple text component
        assert_eq!(
            convert_message(r#"{"text":"Hello World"}"#, "en_US"),
            "Hello World"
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
    fn test_convert_message_json_underlined_and_strikethrough() {
        let result = convert_message(r#"{"text":"Underlined","underlined":true}"#, "en_US");
        assert!(result.contains("Underlined"));
        assert!(result.contains("§n"));

        let result = convert_message(r#"{"text":"Struck","strikethrough":true}"#, "en_US");
        assert!(result.contains("Struck"));
        assert!(result.contains("§m"));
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
        assert_eq!(convert_message(r#""Hello""#, "en_US"), "Hello");
    }

    #[test]
    fn test_convert_message_json_translate() {
        // Translatable component with known key
        assert_eq!(
            convert_message(r#"{"translate":"disconnect.timeout"}"#, "en_US"),
            "Connection timed out"
        );

        // Translatable with fallback
        assert_eq!(
            convert_message(r#"{"translate":"unknown.key","fallback":"Fallback text"}"#, "en_US"),
            "Fallback text"
        );

        // Unknown key without fallback returns key
        assert_eq!(
            convert_message(r#"{"translate":"some.unknown.key"}"#, "en_US"),
            "some.unknown.key"
        );
    }

    #[test]
    fn test_convert_message_json_extra() {
        // Component with extra array
        assert_eq!(
            convert_message(r#"{"text":"Hello ","extra":[{"text":"World"}]}"#, "en_US"),
            "Hello World"
        );

        // Nested extras
        assert_eq!(
            convert_message(r#"{"text":"A","extra":[{"text":"B","extra":[{"text":"C"}]}]}"#, "en_US"),
            "ABC"
        );
    }

    #[test]
    fn test_convert_message_json_array() {
        // Array of components
        assert_eq!(
            convert_message(r#"[{"text":"Hello "},{"text":"World"}]"#, "en_US"),
            "Hello World"
        );

        // Array with plain strings
        assert_eq!(
            convert_message(r#"["Hello"," ","World"]"#, "en_US"),
            "Hello World"
        );
    }

    #[test]
    fn test_convert_message_lenient() {
        // JSON should be parsed
        assert_eq!(
            convert_message_lenient(r#"{"text":"Hello"}"#, "en_US"),
            "Hello"
        );

        // Plain text should pass through
        assert_eq!(
            convert_message_lenient("Plain text", "en_US"),
            "Plain text"
        );

        // Invalid JSON falls back to plain text
        assert_eq!(
            convert_message_lenient("{invalid json", "en_US"),
            "{invalid json"
        );

        // Empty string
        assert_eq!(convert_message_lenient("", "en_US"), "");
    }

    #[test]
    fn test_color_to_code() {
        assert_eq!(color_to_code("red"), Some('c'));
        assert_eq!(color_to_code("RED"), Some('c')); // Case insensitive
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
        assert_eq!(color_to_code("#FFF"), None); // too short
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

    // ==================== restore_formatting_after_newlines Tests ====================
    // Covers GeyserMC/Geyser@91c8aa7e3 ("Optimized message translation", #6562): Bedrock resets
    // ALL active formatting on a literal newline, unlike Java, so it must be re-applied after.

    #[test]
    fn test_restore_formatting_reapplies_color_after_newline() {
        let input = format!("{}cRed\nStill red", COLOR_ESCAPE);
        let result = restore_formatting_after_newlines(&input);
        assert_eq!(result, format!("{}cRed\n{}cStill red", COLOR_ESCAPE, COLOR_ESCAPE));
    }

    #[test]
    fn test_restore_formatting_reapplies_color_and_decoration_after_newline() {
        // The bug this fix targets: the old approach only tracked the last COLOR, so a
        // decoration (bold) active alongside a color would be silently dropped after a newline.
        let input = format!("{}c{}lBold red\nStill both", COLOR_ESCAPE, COLOR_ESCAPE);
        let result = restore_formatting_after_newlines(&input);
        assert_eq!(
            result,
            format!("{}c{}lBold red\n{}c{}lStill both", COLOR_ESCAPE, COLOR_ESCAPE, COLOR_ESCAPE, COLOR_ESCAPE)
        );
    }

    #[test]
    fn test_restore_formatting_multiple_decorations_all_reapplied() {
        let input = format!("{}l{}oBoth\nkept", COLOR_ESCAPE, COLOR_ESCAPE);
        let result = restore_formatting_after_newlines(&input);
        assert_eq!(
            result,
            format!("{}l{}oBoth\n{}l{}okept", COLOR_ESCAPE, COLOR_ESCAPE, COLOR_ESCAPE, COLOR_ESCAPE)
        );
    }

    #[test]
    fn test_restore_formatting_reset_clears_state_before_newline() {
        let input = format!("{}cRed{}rPlain\nStays plain", COLOR_ESCAPE, COLOR_ESCAPE);
        let result = restore_formatting_after_newlines(&input);
        // No formatting re-applied after the newline, since §r cleared everything first.
        assert_eq!(result, format!("{}cRed{}rPlain\nStays plain", COLOR_ESCAPE, COLOR_ESCAPE));
    }

    #[test]
    fn test_restore_formatting_no_active_formatting_no_op_on_newline() {
        let input = "Plain\ntext";
        assert_eq!(restore_formatting_after_newlines(input), "Plain\ntext");
    }

    #[test]
    fn test_restore_formatting_strips_dangling_trailing_escape() {
        let input = format!("Hello{}", COLOR_ESCAPE);
        assert_eq!(restore_formatting_after_newlines(&input), "Hello");
    }

    #[test]
    fn test_restore_formatting_strips_trailing_reset() {
        let input = format!("Hello{}r", COLOR_ESCAPE);
        assert_eq!(restore_formatting_after_newlines(&input), "Hello");
    }

    #[test]
    fn test_restore_formatting_new_color_replaces_prior_decoration_state() {
        // Matches Java: setting a new color resets prior decorations too (`1 << index` replaces
        // the whole bitset, rather than OR-ing in).
        let input = format!("{}lBold{}cRed only\nkept", COLOR_ESCAPE, COLOR_ESCAPE);
        let result = restore_formatting_after_newlines(&input);
        assert_eq!(
            result,
            format!("{}lBold{}cRed only\n{}ckept", COLOR_ESCAPE, COLOR_ESCAPE, COLOR_ESCAPE)
        );
    }
}
