//! Fields of a dialog and what the player filled in
//!
//! Ported from: org/geysermc/geyser/session/dialog/input/DialogInput.java
//! Ported from: org/geysermc/geyser/session/dialog/input/DialogInputParseException.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/dialog/input/DialogInput.java
//! Ported from: org/geysermc/geyser/session/dialog/input/BooleanInput.java
//! Ported from: org/geysermc/geyser/session/dialog/input/NumberRangeInput.java
//! Ported from: org/geysermc/geyser/session/dialog/input/SingleOptionInput.java
//! Ported from: org/geysermc/geyser/session/dialog/input/TextInput.java
//! Ported from: org/geysermc/geyser/session/dialog/input/ParsedInputs.java

use std::sync::Arc;

use nbtx::Value;

use crate::session::form::{Form, FormValues};
use crate::session::GeyserSession;
use crate::text::GeyserLocale;
use crate::translator::text::TextTranslator;
use crate::util::nbt_map::{Compound, NbtMapExt};
use crate::util::MinecraftKey;

use super::component;

#[derive(Debug)]
pub struct DialogInput {
    key: String,
    /// A component in JSON, `None` if it's hidden
    label: Option<String>,
    kind: Kind,
    default: InputValue,
}

#[derive(Debug)]
enum Kind {
    Boolean {
        on_true: String,
        on_false: String,
    },
    NumberRange {
        start: f32,
        end: f32,
        step: f32,
    },
    /// The IDs and labels of the options, which are components in JSON
    SingleOption(Vec<(String, Option<String>)>),
    Text {
        max_length: usize,
    },
}

#[derive(Debug, Clone, PartialEq)]
enum InputValue {
    Boolean(bool),
    Number(f32),
    /// A text or the ID of an option
    Text(String),
}

impl DialogInput {
    pub fn read(map: &Compound) -> Result<Self, &'static str> {
        let number = |key, default| map.number(key).map_or(default, |value| value as f32);
        let label = component(map.get("label"))?;
        let kind = MinecraftKey::parse(map.string("type")).to_string();
        // Only these have the option to hide it
        let hidden = matches!(kind.as_str(), "minecraft:text" | "minecraft:single_option")
            && !map.bool_or("label_visible", true);
        let label = (!hidden).then_some(label);

        let (kind, default) = match kind.as_str() {
            "minecraft:boolean" => (
                Kind::Boolean {
                    on_true: map.string_or_none("on_true").unwrap_or("true").to_string(),
                    on_false: map.string_or_none("on_false").unwrap_or("false").to_string(),
                },
                InputValue::Boolean(map.bool_or("initial", false)),
            ),
            "minecraft:number_range" => {
                let (start, end, step) = (number("start", 0.0), number("end", 0.0), number("step", 1.0));
                // The client can't show anything else
                if !(step > 0.0 && start <= end) {
                    return Err("the range of a number input is invalid");
                }
                let initial = number("initial", start + (end - start) / 2.0);
                (Kind::NumberRange { start, end, step }, InputValue::Number(initial))
            }
            "minecraft:single_option" => {
                let mut options = Vec::new();
                let mut initial = 0;
                for option in map.compounds("options") {
                    if option.bool_or("initial", false) {
                        initial = options.len();
                    }
                    let id = option.string("id").to_string();
                    let label = option.get("display").map(|label| component(Some(label))).transpose()?;
                    options.push((id, label));
                }
                let default = options.get(initial).ok_or("an input has no options")?.0.clone();
                (Kind::SingleOption(options), InputValue::Text(default))
            }
            "minecraft:text" => (
                Kind::Text { max_length: map.long_or_none("max_length").unwrap_or(32) as usize },
                InputValue::Text(map.string("initial").to_string()),
            ),
            _ => return Err("unknown type of an input"),
        };
        Ok(Self { key: map.string("key").to_string(), label, kind, default })
    }

    fn add_to(&self, form: Form, translator: &dyn TextTranslator, value: &InputValue) -> Form {
        let label = self.label.as_ref().map_or_else(String::new, |label| translator.convert_text(label));
        match (&self.kind, value) {
            (Kind::Boolean { .. }, InputValue::Boolean(value)) => form.toggle(&label, *value),
            // Java shows the value in the label of the slider, a Bedrock client can't change it
            (Kind::NumberRange { start, end, step }, InputValue::Number(value)) => {
                form.slider(&label, *start, *end, *step, *value)
            }
            (Kind::SingleOption(options), InputValue::Text(value)) => {
                let text = |(id, label): &(String, Option<String>)| match label {
                    Some(label) => translator.convert_text(label),
                    None => id.clone(),
                };
                let labels: Vec<_> = options.iter().map(text).collect();
                let selected = options.iter().position(|(id, _)| id == value).unwrap_or_default();
                form.dropdown(&label, &labels, selected)
            }
            (_, InputValue::Text(value)) => form.input(&label, "", value),
            _ => form,
        }
    }

    fn read_value(&self, values: &mut FormValues) -> InputValue {
        match &self.kind {
            Kind::Boolean { .. } => InputValue::Boolean(values.next_toggle()),
            Kind::NumberRange { .. } => InputValue::Number(values.next_number()),
            Kind::SingleOption(options) => {
                let selected = options.get(values.next_index());
                selected.map_or_else(|| self.default.clone(), |(id, _)| InputValue::Text(id.clone()))
            }
            Kind::Text { .. } => InputValue::Text(values.next_text()),
        }
    }

    /// How long the text can be if it is too long
    fn exceeded_limit(&self, value: &InputValue) -> Option<usize> {
        match (&self.kind, value) {
            (Kind::Text { max_length }, InputValue::Text(text)) if text.encode_utf16().count() > *max_length => {
                Some(*max_length)
            }
            _ => None,
        }
    }
}

/// What the player filled in
///
/// Ported from: `ParsedInputs`
#[derive(Clone, Default)]
pub struct ParsedInputs {
    values: Vec<(Arc<DialogInput>, InputValue)>,
    /// What the server filled in is never wrong
    is_from_player: bool,
}

impl ParsedInputs {
    /// What is filled in at the beginning
    pub fn defaults(inputs: &[Arc<DialogInput>]) -> Self {
        let values = inputs.iter().map(|input| (input.clone(), input.default.clone())).collect();
        Self { values, is_from_player: false }
    }

    pub fn read(inputs: &[Arc<DialogInput>], values: &mut FormValues) -> Self {
        let values = inputs.iter().map(|input| (input.clone(), input.read_value(values))).collect();
        Self { values, is_from_player: true }
    }

    pub fn has_errors(&self) -> bool {
        self.values.iter().any(|(input, value)| self.exceeded_limit(input, value).is_some())
    }

    fn exceeded_limit(&self, input: &DialogInput, value: &InputValue) -> Option<usize> {
        input.exceeded_limit(value).filter(|_| self.is_from_player)
    }

    /// Adds the fields with these values and what is wrong with them
    pub fn add_to(&self, mut form: Form, session: &GeyserSession) -> Form {
        let locale = session.locale();
        let translate = |key, args: &[&str]| GeyserLocale::get_player_locale_string(key, &locale, args);
        for (input, value) in &self.values {
            if let Some(limit) = self.exceeded_limit(input, value) {
                let error = translate("geyser.dialogs.text_input_limit", &[&limit.to_string()]);
                form = form
                    .label(&format!("§c{}", translate("geyser.dialogs.input_validation_error", &[&error])))
                    .label(&format!("§c{}", translate("geyser.dialogs.input_adjust", &[])));
            }
            form = input.add_to(form, session, value);
        }
        form
    }

    /// The text for a variable in a command, it is empty if there is no such field
    pub fn substitution(&self, key: &str) -> String {
        let Some((input, value)) = self.values.iter().find(|(input, _)| input.key == key) else {
            return String::new();
        };
        match (&input.kind, value) {
            (Kind::Boolean { on_true, .. }, InputValue::Boolean(true)) => on_true.clone(),
            (Kind::Boolean { on_false, .. }, _) => on_false.clone(),
            (_, InputValue::Number(number)) if *number as i32 as f32 == *number => (*number as i32).to_string(),
            (_, InputValue::Number(number)) => format!("{number:?}"),
            (_, InputValue::Boolean(value)) => value.to_string(),
            (_, InputValue::Text(text)) => text.clone(),
        }
    }

    pub fn as_nbt_map(&self) -> Compound {
        let tag = |value: &InputValue| match value {
            InputValue::Boolean(value) => Value::Byte(i8::from(*value)),
            InputValue::Number(number) => Value::Float(*number),
            InputValue::Text(text) => Value::String(text.clone()),
        };
        self.values.iter().map(|(input, value)| (input.key.clone(), tag(value))).collect()
    }
}
