//! Dialog input types
//!
//! Ported from:
//! - org/geysermc/geyser/session/dialog/input/DialogInput.java
//! - org/geysermc/geyser/session/dialog/input/BooleanInput.java
//! - org/geysermc/geyser/session/dialog/input/TextInput.java
//! - org/geysermc/geyser/session/dialog/input/NumberRangeInput.java
//! - org/geysermc/geyser/session/dialog/input/SingleOptionInput.java
//! - org/geysermc/geyser/session/dialog/input/ParsedInputs.java
//!
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/session/dialog/input
//!
//! Defines input types for dialog forms.

use std::collections::HashMap;

use crate::util::MinecraftKey;

/// Types of dialog inputs
#[derive(Debug, Clone)]
pub enum DialogInputType {
    /// Boolean toggle input
    Boolean(BooleanInput),
    /// Text input field
    Text(TextInput),
    /// Number range slider
    NumberRange(NumberRangeInput),
    /// Single option selector (dropdown)
    SingleOption(SingleOptionInput),
}

impl DialogInputType {
    /// Read a dialog input from NBT/JSON data
    pub fn read(data: &HashMap<String, serde_json::Value>) -> Option<Self> {
        let type_str = data.get("type")?.as_str()?;
        let key = MinecraftKey::parse(type_str);

        match key.path() {
            "boolean" => Some(DialogInputType::Boolean(BooleanInput::read(data)?)),
            "text" => Some(DialogInputType::Text(TextInput::read(data)?)),
            "number_range" => Some(DialogInputType::NumberRange(NumberRangeInput::read(data)?)),
            "single_option" => Some(DialogInputType::SingleOption(SingleOptionInput::read(data)?)),
            _ => None,
        }
    }

    /// Get the key name for this input
    pub fn key(&self) -> &str {
        match self {
            DialogInputType::Boolean(i) => &i.key,
            DialogInputType::Text(i) => &i.key,
            DialogInputType::NumberRange(i) => &i.key,
            DialogInputType::SingleOption(i) => &i.key,
        }
    }

    /// Get the label for this input
    pub fn label(&self) -> &str {
        match self {
            DialogInputType::Boolean(i) => &i.label,
            DialogInputType::Text(i) => &i.label,
            DialogInputType::NumberRange(i) => &i.label,
            DialogInputType::SingleOption(i) => &i.label,
        }
    }
}

/// A dialog input field
#[derive(Debug, Clone)]
pub struct DialogInput {
    /// The input type and configuration
    pub input_type: DialogInputType,
}

impl DialogInput {
    /// Read a dialog input from NBT/JSON data
    pub fn read(data: &HashMap<String, serde_json::Value>) -> Option<Self> {
        Some(Self {
            input_type: DialogInputType::read(data)?,
        })
    }

    /// Read a list of dialog inputs from NBT/JSON data
    pub fn read_list(data: &[serde_json::Value]) -> Vec<Self> {
        data.iter()
            .filter_map(|v| {
                v.as_object().and_then(|obj| {
                    let map: HashMap<String, serde_json::Value> = obj.iter()
                        .map(|(k, v)| (k.clone(), v.clone()))
                        .collect();
                    Self::read(&map)
                })
            })
            .collect()
    }
}

/// Boolean toggle input
#[derive(Debug, Clone)]
pub struct BooleanInput {
    /// Input key name
    pub key: String,
    /// Input label
    pub label: String,
    /// Initial value
    pub initial: bool,
    /// String to use when true (for substitution)
    pub on_true: String,
    /// String to use when false (for substitution)
    pub on_false: String,
}

impl BooleanInput {
    fn read(data: &HashMap<String, serde_json::Value>) -> Option<Self> {
        Some(Self {
            key: data.get("key")?.as_str()?.to_string(),
            label: data.get("label")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            initial: data.get("initial")
                .and_then(|v| v.as_bool())
                .unwrap_or(false),
            on_true: data.get("on_true")
                .and_then(|v| v.as_str())
                .unwrap_or("true")
                .to_string(),
            on_false: data.get("on_false")
                .and_then(|v| v.as_str())
                .unwrap_or("false")
                .to_string(),
        })
    }
}

/// Text input field
#[derive(Debug, Clone)]
pub struct TextInput {
    /// Input key name
    pub key: String,
    /// Input label
    pub label: String,
    /// Whether the label is visible
    pub label_visible: bool,
    /// Initial value
    pub initial: String,
    /// Maximum text length
    pub max_length: i32,
}

impl TextInput {
    fn read(data: &HashMap<String, serde_json::Value>) -> Option<Self> {
        Some(Self {
            key: data.get("key")?.as_str()?.to_string(),
            label: data.get("label")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            label_visible: data.get("label_visible")
                .and_then(|v| v.as_bool())
                .unwrap_or(true),
            initial: data.get("initial")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            max_length: data.get("max_length")
                .and_then(|v| v.as_i64())
                .unwrap_or(32) as i32,
        })
    }
}

/// Number range input (slider)
#[derive(Debug, Clone)]
pub struct NumberRangeInput {
    /// Input key name
    pub key: String,
    /// Input label
    pub label: String,
    /// Width type (determines step size)
    pub width: NumberRangeWidth,
    /// Minimum value
    pub min: i32,
    /// Maximum value
    pub max: i32,
    /// Initial value
    pub initial: i32,
}

/// Number range width type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NumberRangeWidth {
    /// Byte width (0-255)
    Byte,
    /// Short width (0-65535)
    Short,
    /// Int width (full range)
    Int,
}

impl NumberRangeWidth {
    fn from_str(s: &str) -> Self {
        match s {
            "byte" => Self::Byte,
            "short" => Self::Short,
            _ => Self::Int,
        }
    }

    /// Get the step size for this width
    pub fn step(&self) -> i32 {
        match self {
            NumberRangeWidth::Byte => 1,
            NumberRangeWidth::Short => 1,
            NumberRangeWidth::Int => 1,
        }
    }
}

impl NumberRangeInput {
    fn read(data: &HashMap<String, serde_json::Value>) -> Option<Self> {
        let min = data.get("min")
            .and_then(|v| v.as_i64())
            .unwrap_or(0) as i32;
        let max = data.get("max")
            .and_then(|v| v.as_i64())
            .unwrap_or(100) as i32;

        Some(Self {
            key: data.get("key")?.as_str()?.to_string(),
            label: data.get("label")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            width: data.get("width")
                .and_then(|v| v.as_str())
                .map(NumberRangeWidth::from_str)
                .unwrap_or(NumberRangeWidth::Int),
            min,
            max,
            initial: data.get("initial")
                .and_then(|v| v.as_i64())
                .unwrap_or(min as i64) as i32,
        })
    }
}

/// Single option selector (dropdown)
#[derive(Debug, Clone)]
pub struct SingleOptionInput {
    /// Input key name
    pub key: String,
    /// Input label
    pub label: String,
    /// Available options
    pub options: Vec<SingleOptionValue>,
    /// Initial selected index
    pub initial: i32,
}

/// A single option value
#[derive(Debug, Clone)]
pub struct SingleOptionValue {
    /// Display name
    pub display: String,
    /// Value ID
    pub id: String,
}

impl SingleOptionInput {
    fn read(data: &HashMap<String, serde_json::Value>) -> Option<Self> {
        let options = data.get("options")?
            .as_array()?
            .iter()
            .filter_map(|v| {
                let obj = v.as_object()?;
                Some(SingleOptionValue {
                    display: obj.get("display")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                    id: obj.get("id")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                })
            })
            .collect();

        Some(Self {
            key: data.get("key")?.as_str()?.to_string(),
            label: data.get("label")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            options,
            initial: data.get("initial")
                .and_then(|v| v.as_i64())
                .unwrap_or(0) as i32,
        })
    }
}

/// Parsed input values from a form response
#[derive(Debug, Clone, Default)]
pub struct ParsedInputs {
    /// Boolean values by key
    pub booleans: HashMap<String, bool>,
    /// String values by key
    pub strings: HashMap<String, String>,
    /// Integer values by key
    pub integers: HashMap<String, i32>,
    /// Whether there were parsing errors
    pub has_errors: bool,
}

impl ParsedInputs {
    /// Get empty inputs (use new() instead of EMPTY for const contexts)
    pub fn empty() -> Self {
        Self::default()
    }

    /// Create new empty parsed inputs
    pub fn new() -> Self {
        Self::default()
    }

    /// Get a substitution value for a variable
    pub fn get_substitution(&self, key: &str) -> String {
        if let Some(v) = self.booleans.get(key) {
            return v.to_string();
        }
        if let Some(v) = self.strings.get(key) {
            return v.clone();
        }
        if let Some(v) = self.integers.get(key) {
            return v.to_string();
        }
        String::new()
    }

    /// Check if there were parsing errors
    pub fn has_errors(&self) -> bool {
        self.has_errors
    }

    /// Convert to a map for sending to server
    pub fn as_map(&self) -> HashMap<String, serde_json::Value> {
        let mut map = HashMap::new();
        for (k, v) in &self.booleans {
            map.insert(k.clone(), serde_json::Value::Bool(*v));
        }
        for (k, v) in &self.strings {
            map.insert(k.clone(), serde_json::Value::String(v.clone()));
        }
        for (k, v) in &self.integers {
            map.insert(k.clone(), serde_json::json!(*v));
        }
        map
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parsed_inputs_substitution() {
        let mut inputs = ParsedInputs::new();
        inputs.strings.insert("name".to_string(), "Steve".to_string());
        inputs.integers.insert("age".to_string(), 25);
        inputs.booleans.insert("active".to_string(), true);

        assert_eq!(inputs.get_substitution("name"), "Steve");
        assert_eq!(inputs.get_substitution("age"), "25");
        assert_eq!(inputs.get_substitution("active"), "true");
        assert_eq!(inputs.get_substitution("unknown"), "");
    }
}
