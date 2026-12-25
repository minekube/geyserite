//! The inputs of a dialog
//!
//! Ported from: org/geysermc/geyser/session/dialog/input/DialogInput.java
//! Ported from: org/geysermc/geyser/session/dialog/input/BooleanInput.java
//! Ported from: org/geysermc/geyser/session/dialog/input/NumberRangeInput.java
//! Ported from: org/geysermc/geyser/session/dialog/input/SingleOptionInput.java
//! Ported from: org/geysermc/geyser/session/dialog/input/TextInput.java
//! Ported from: org/geysermc/geyser/session/dialog/input/ParsedInputs.java
//! Ported from: org/geysermc/geyser/session/dialog/input/DialogInputParseException.java
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/session/dialog/input

use std::sync::Arc;

use nbtx::Value;
use serde_json::Value as Component;

use super::dialog::component;
use crate::session::cache::FormValue;
use crate::session::CustomFormElement;
use crate::text::GeyserLocale;
use crate::translator::text::convert_component;
use crate::util::nbt_map::{Compound, NbtMapExt};
use crate::util::MinecraftKey;

#[derive(Debug, Clone)]
pub struct DialogInput {
    key: String,
    label: Component,
    kind: InputKind,
}

#[derive(Debug, Clone)]
enum InputKind {
    Boolean { initial: bool, on_true: String, on_false: String },
    NumberRange { start: f32, end: f32, step: f32, initial: f32 },
    SingleOption { label_visible: bool, options: Vec<SingleOption>, initial: usize },
    Text { label_visible: bool, initial: String, max_length: usize },
}

#[derive(Debug, Clone)]
struct SingleOption {
    id: String,
    display: Option<Component>,
}

impl DialogInput {
    pub(super) fn read(map: &Compound) -> Result<Self, String> {
        let string = |key, default: &str| map.string_or_none(key).unwrap_or(default).to_string();
        let boolean = |key, default| map.long_or_none(key).map_or(default, |value| value != 0);
        let label_visible = boolean("label_visible", true);

        let kind = match MinecraftKey::parse(map.string("type")).as_string().as_str() {
            "minecraft:boolean" => InputKind::Boolean {
                initial: boolean("initial", false),
                on_true: string("on_true", "true"),
                on_false: string("on_false", "false"),
            },
            "minecraft:number_range" => {
                let number = |key, default| map.number(key).map_or(default, |value| value as f32);
                let (start, end) = (number("start", 0.0), number("end", 0.0));
                InputKind::NumberRange {
                    start,
                    end,
                    step: number("step", 1.0),
                    initial: number("initial", start + (end - start) / 2.0),
                }
            }
            "minecraft:single_option" => {
                let option = |option: &Compound| SingleOption {
                    id: option.string("id").to_string(),
                    display: option.get("display").map(|_| component(option, "display")),
                };
                let options: Vec<_> = map.compounds("options").map(option).collect();
                if options.is_empty() {
                    return Err("a single_option input has no options".to_string());
                }
                let initial = map.compounds("options").enumerate().filter(|(_, option)| option.byte("initial") != 0);
                InputKind::SingleOption { label_visible, options, initial: initial.last().map_or(0, |(index, _)| index) }
            }
            "minecraft:text" => InputKind::Text {
                label_visible,
                initial: string("initial", ""),
                max_length: map.long_or_none("max_length").map_or(32, |length| length.max(0) as usize),
            },
            kind => return Err(format!("unknown dialog input type {kind}")),
        };
        Ok(Self { key: map.string("key").to_string(), label: component(map, "label"), kind })
    }

    fn default_value(&self) -> InputValue {
        match &self.kind {
            InputKind::Boolean { initial, .. } => InputValue::Boolean(*initial),
            InputKind::NumberRange { initial, .. } => InputValue::Number(*initial),
            InputKind::SingleOption { options, initial, .. } => InputValue::Text(options[*initial].id.clone()),
            InputKind::Text { initial, .. } => InputValue::Text(initial.clone()),
        }
    }

    fn element(&self, value: &InputValue, locale: &str) -> CustomFormElement {
        let label = |visible| if visible { convert_component(&self.label, locale) } else { String::new() };
        match (&self.kind, value) {
            (InputKind::Boolean { .. }, value) => {
                CustomFormElement::Toggle { text: label(true), default: *value == InputValue::Boolean(true) }
            }
            // Java also shows the value in the label while the slider moves
            (InputKind::NumberRange { start, end, step, initial }, value) => CustomFormElement::Slider {
                text: label(true),
                min: *start,
                max: *end,
                step: *step,
                default: if let InputValue::Number(value) = value { *value } else { *initial },
            },
            (InputKind::SingleOption { label_visible, options, initial }, value) => CustomFormElement::Dropdown {
                text: label(*label_visible),
                options: options
                    .iter()
                    .map(|option| match &option.display {
                        Some(display) => convert_component(display, locale),
                        None => option.id.clone(),
                    })
                    .collect(),
                default: options
                    .iter()
                    .position(|option| *value == InputValue::Text(option.id.clone()))
                    .unwrap_or(*initial),
            },
            (InputKind::Text { label_visible, initial, .. }, value) => CustomFormElement::Input {
                text: label(*label_visible),
                placeholder: String::new(),
                default: if let InputValue::Text(value) = value { value.clone() } else { initial.clone() },
            },
        }
    }

    /// The value in the response of the form. It is `None` if the client sent something else.
    fn parse(&self, response: &FormValue) -> Option<InputValue> {
        Some(match (&self.kind, response) {
            (InputKind::Boolean { .. }, FormValue::Bool(value)) => InputValue::Boolean(*value),
            (InputKind::NumberRange { .. }, FormValue::Number(value)) => InputValue::Number(*value as f32),
            (InputKind::SingleOption { options, .. }, FormValue::Number(index)) => {
                InputValue::Text(options.get(*index as usize)?.id.clone())
            }
            (InputKind::Text { .. }, FormValue::String(text)) => InputValue::Text(text.clone()),
            _ => return None,
        })
    }

    /// Why the value can't be used
    fn error(&self, value: &InputValue, locale: &str) -> Option<String> {
        match (&self.kind, value) {
            (InputKind::Text { max_length, .. }, InputValue::Text(text)) if text.encode_utf16().count() > *max_length => {
                Some(GeyserLocale::get_player_locale_string(
                    "geyser.dialogs.text_input_limit",
                    locale,
                    &[&max_length.to_string()],
                ))
            }
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
enum InputValue {
    Boolean(bool),
    Number(f32),
    Text(String),
}

/// The inputs of a dialog with what the player entered
#[derive(Debug, Clone, Default)]
pub struct ParsedInputs(Vec<(Arc<DialogInput>, InputValue)>);

impl ParsedInputs {
    pub(super) fn defaults(inputs: &[Arc<DialogInput>]) -> Self {
        Self(inputs.iter().map(|input| (input.clone(), input.default_value())).collect())
    }

    /// Reads the response of the form. It is `None` if the response doesn't fit the form.
    pub(super) fn parse(inputs: &[Arc<DialogInput>], response: &[FormValue]) -> Option<Self> {
        let value = |(index, input): (usize, &Arc<DialogInput>)| Some((input.clone(), input.parse(response.get(index)?)?));
        inputs.iter().enumerate().map(value).collect::<Option<_>>().map(Self)
    }

    pub(super) fn has_errors(&self, locale: &str) -> bool {
        self.0.iter().any(|(input, value)| input.error(value, locale).is_some())
    }

    /// The parts of a form with these values, and with the errors above the wrong ones
    pub(super) fn elements(&self, locale: &str) -> Vec<CustomFormElement> {
        let mut elements = Vec::new();
        for (input, value) in &self.0 {
            if let Some(error) = input.error(value, locale) {
                let text = |key, args: &[&str]| GeyserLocale::get_player_locale_string(key, locale, args);
                for line in [
                    text("geyser.dialogs.input_validation_error", &[&error]),
                    text("geyser.dialogs.input_adjust", &[]),
                ] {
                    elements.push(CustomFormElement::label(format!("§c{line}")));
                }
            }
            elements.push(input.element(value, locale));
        }
        elements
    }

    /// The text that replaces a variable of a command, which is empty for unknown inputs like on Java
    pub(super) fn substitution(&self, key: &str) -> String {
        let Some((input, value)) = self.0.iter().find(|(input, _)| input.key == key) else {
            return String::new();
        };
        match (value, &input.kind) {
            (InputValue::Boolean(true), InputKind::Boolean { on_true, .. }) => on_true.clone(),
            (InputValue::Boolean(false), InputKind::Boolean { on_false, .. }) => on_false.clone(),
            (InputValue::Boolean(value), _) => value.to_string(),
            // Whole numbers have no fraction
            (InputValue::Number(value), _) => value.to_string(),
            (InputValue::Text(value), _) => value.clone(),
        }
    }

    pub(super) fn to_nbt(&self) -> Compound {
        let value = |value: &InputValue| match value {
            InputValue::Boolean(value) => Value::Byte(i8::from(*value)),
            InputValue::Number(value) => Value::Float(*value),
            InputValue::Text(value) => Value::String(value.clone()),
        };
        self.0.iter().map(|(input, it)| (input.key.clone(), value(it))).collect()
    }
}
