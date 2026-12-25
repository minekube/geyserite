//! Writes text for a place where the Bedrock client already puts its own format codes in front of
//! it, such as item names and lore. Only the codes that are needed to get from the current style
//! to the next one are written.
//!
//! On Bedrock a color code keeps bold, italic and obfuscated on; only a reset turns them off.
//!
//! Ported from: org/geysermc/geyser/translator/text/BedrockStyleWriter.java

use super::component_node::{Fields, Node};

use super::component::{decoration, Output, DECORATIONS};
use super::text::{color_to_code, COLOR_ESCAPE, RESET};

const JAVA_COLOR_CODES: &str = "0123456789abcdef";
const WHITE: char = 'f';

/// What Bedrock can show of a style
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BedrockStyle {
    /// The code of the color, `None` if it's unknown
    pub color: Option<char>,
    pub obfuscated: bool,
    pub bold: bool,
    pub italic: bool,
}

impl BedrockStyle {
    /// In the order of [`DECORATIONS`]
    fn decorations(self) -> [bool; 3] {
        [self.obfuscated, self.bold, self.italic]
    }
}

pub(super) struct BedrockStyleWriter {
    output: String,
    /// The style of every open component
    styles: Vec<BedrockStyle>,
    /// The current color code, `None` while it's unknown
    color: Option<char>,
    decorations: [bool; 3],
    /// After a line break the client's style is unknown, so everything is written again
    unknown_state: bool,
    /// Whether the style of the current text was written since it started, or since the last line
    /// break or legacy reset
    style_written: bool,
    /// Whether a legacy code in the current text changed its style. Java keeps that style across a
    /// line break.
    legacy_styled: bool,
}

impl BedrockStyleWriter {
    /// `client_style` is what the Bedrock client applies in front of the text
    pub(super) fn new(client_style: BedrockStyle) -> Self {
        Self {
            output: String::new(),
            styles: vec![BedrockStyle::default()],
            color: client_style.color,
            decorations: client_style.decorations(),
            unknown_state: false,
            style_written: false,
            legacy_styled: false,
        }
    }

    fn code(&mut self, code: char) {
        self.output.push(COLOR_ESCAPE);
        self.output.push(code);
    }

    fn write(&mut self, style: BedrockStyle, text: &str) {
        if !text.is_empty() {
            self.write_style(style);
            self.output.push_str(text);
        }
    }

    fn write_style(&mut self, style: BedrockStyle) {
        if !self.style_written {
            self.switch_to(style);
            self.style_written = true;
        }
    }

    /// A legacy format code in the text itself, read like Java's `StringDecomposer.iterateFormatted`:
    /// codes are case-insensitive, a color code turns bold, italic and obfuscated off, a reset goes
    /// back to the component's own style, and unknown codes are dropped. So are strikethrough and
    /// underline: Bedrock has neither, and its `m` and `n` are colors.
    fn legacy_code(&mut self, code: char) {
        let code = code.to_ascii_lowercase();
        if code == 'r' {
            // Not written: the component's style is written again before the next text
            self.style_written = false;
            self.legacy_styled = false;
            return;
        }
        if let Some(index) = DECORATIONS.find(code) {
            self.decorations[index] = true;
        } else if JAVA_COLOR_CODES.contains(code) {
            if self.decorations.contains(&true) {
                self.output.push_str(RESET);
                self.decorations = [false; 3];
            }
            self.color = Some(code);
        } else {
            return;
        }
        self.legacy_styled = true;
        self.code(code);
    }

    /// Writes everything of the current style again after a line break
    fn write_current_style(&mut self) {
        self.output.push_str(RESET);
        self.code(self.color.unwrap_or(WHITE));
        for (active, code) in self.decorations.into_iter().zip(DECORATIONS.chars()) {
            if active {
                self.code(code);
            }
        }
    }

    /// Switches to a style, such as the one that the client's own text after ours should have
    pub(super) fn switch_to(&mut self, style: BedrockStyle) {
        let color = style.color.unwrap_or(WHITE);
        let decorations = style.decorations();
        let has_ended = self.decorations.iter().zip(decorations).any(|(old, new)| *old && !new);
        if self.unknown_state || has_ended {
            self.output.push_str(RESET);
            self.code(color);
            self.decorations = [false; 3];
            self.unknown_state = false;
        } else if self.color != Some(color) {
            self.code(color);
        }
        for (index, code) in DECORATIONS.chars().enumerate() {
            if decorations[index] && !self.decorations[index] {
                self.code(code);
            }
        }
        self.color = Some(color);
        self.decorations = decorations;
    }

    pub(super) fn result(self) -> String {
        self.output
    }
}

impl Output for BedrockStyleWriter {
    fn push_style(&mut self, component: &Fields) {
        let mut style = self.styles.last().copied().unwrap_or_default();
        let color = component.get("color").and_then(Node::as_str).and_then(color_to_code);
        style.color = color.or(style.color);
        for (key, active) in
            [("obfuscated", &mut style.obfuscated), ("bold", &mut style.bold), ("italic", &mut style.italic)]
        {
            *active = decoration(component, key).unwrap_or(*active);
        }
        self.styles.push(style);
    }

    fn pop_style(&mut self) {
        self.styles.pop();
    }

    fn text(&mut self, text: &str) {
        let style = self.styles.last().copied().unwrap_or_default();
        self.style_written = false;
        self.legacy_styled = false;
        let mut rest = text;
        while let Some(end) = rest.find(['\n', COLOR_ESCAPE]) {
            self.write(style, &rest[..end]);
            let mut following = rest[end..].chars();
            if following.next() == Some('\n') {
                self.output.push('\n');
                if self.legacy_styled {
                    // The client's style is lost at a line break, so the style set by legacy codes
                    // is written again
                    self.write_current_style();
                } else {
                    self.unknown_state = true;
                    self.style_written = false;
                }
            } else if let Some(code) = following.next() {
                self.write_style(style);
                self.legacy_code(code);
            }
            // Java drops a section sign at the end of the text
            rest = following.as_str();
        }
        self.write(style, rest);
    }
}

/// Ported from: `BedrockStyleWriterTest`
#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;
    use crate::translator::text::convert_message_after_client_style;

    const LORE: BedrockStyle = BedrockStyle { color: Some('5'), italic: true, bold: false, obfuscated: false };
    const NAME: BedrockStyle = BedrockStyle { color: None, ..LORE };

    fn colored(color: char) -> BedrockStyle {
        BedrockStyle { color: Some(color), ..Default::default() }
    }

    /// A text in the style of the lore, with these fields on top
    fn lore_with(text: &str, fields: Value) -> Value {
        let mut component = serde_json::json!({"text": text, "color": "dark_purple", "italic": true});
        component.as_object_mut().unwrap().extend(fields.as_object().unwrap().clone());
        component
    }

    fn write(component: Value, client: BedrockStyle, trailing: Option<BedrockStyle>) -> String {
        convert_message_after_client_style(&component.to_string(), "en_us", client, trailing)
    }

    fn lore(text: &str) -> String {
        write(lore_with(text, serde_json::json!({})), LORE, None)
    }

    #[test]
    fn same_style_as_client_needs_no_codes() {
        assert_eq!(lore("lore"), "lore");
    }

    #[test]
    fn unknown_client_color_is_always_written() {
        let name = serde_json::json!({"text": "name", "color": "white", "italic": true});
        assert_eq!(write(name, NAME, None), "§fname");
    }

    #[test]
    fn decoration_off_needs_reset() {
        assert_eq!(write(lore_with("lore", serde_json::json!({"italic": false})), LORE, None), "§r§5lore");
    }

    #[test]
    fn obfuscated_is_added() {
        assert_eq!(write(lore_with("lore", serde_json::json!({"obfuscated": true})), LORE, None), "§klore");
    }

    #[test]
    fn hex_color_uses_nearest_code() {
        assert_eq!(write(lore_with("lore", serde_json::json!({"color": "#FF5556"})), LORE, None), "§clore");
    }

    #[test]
    fn newline_writes_the_style_again() {
        assert_eq!(lore("a\nb"), "a\n§r§5§ob");
    }

    #[test]
    fn empty_lines_get_no_codes() {
        assert_eq!(lore("a\n\nb"), "a\n\n§r§5§ob");
    }

    #[test]
    fn legacy_color_in_text_lasts_past_a_line_break() {
        assert_eq!(lore("§cfoo\nbar"), "§r§cfoo\n§r§cbar");
    }

    #[test]
    fn legacy_color_in_text_turns_decorations_off() {
        assert_eq!(lore("§cRed"), "§r§cRed");
    }

    #[test]
    fn legacy_color_in_text_is_undone_for_the_next_component() {
        let line = lore_with("", serde_json::json!({"extra": ["§cA", "B"]}));
        assert_eq!(write(line, LORE, None), "§r§cA§5§oB");
    }

    #[test]
    fn legacy_reset_in_text_goes_back_to_the_component_style() {
        assert_eq!(lore("§ca§rb"), "§r§ca§5§ob");
    }

    #[test]
    fn legacy_reset_at_the_end_of_text_is_left_out() {
        let line = lore_with("", serde_json::json!({"extra": ["a§r", "b"]}));
        assert_eq!(write(line, LORE, None), "ab");
    }

    #[test]
    fn trailing_style_undoes_legacy_color_in_text() {
        let text = serde_json::json!({"text": "§cFoo", "color": "white"});
        assert_eq!(write(text, colored('7'), Some(colored('f'))), "§f§cFoo§f");
    }

    #[test]
    fn legacy_codes_are_case_insensitive() {
        assert_eq!(lore("§CRed"), "§r§cRed");
    }

    #[test]
    fn legacy_codes_java_does_not_have_are_dropped() {
        assert_eq!(lore("§glo§mr§ne"), "lore");
    }

    #[test]
    fn dangling_section_sign_is_dropped() {
        assert_eq!(lore("lore§"), "lore");
    }
}
