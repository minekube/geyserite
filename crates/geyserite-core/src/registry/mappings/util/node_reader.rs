//! Reading the elements of a mappings file, with errors that say where in it they are
//!
//! Ported from: org/geysermc/geyser/registry/mappings/util/MappingsUtil.java
//! Ported from: org/geysermc/geyser/registry/mappings/util/NodeReader.java

use geyserite_api::{CreativeCategory, Identifier};
use serde_json::{Map, Value};
use uuid::Uuid;

use crate::constants::GEYSER_CUSTOM_NAMESPACE;
use crate::item::InvalidCustomMappingsFileException;

pub type MappingResult<T> = Result<T, InvalidCustomMappingsFileException>;
/// What a reader makes of a primitive
pub type ReadResult<T> = Result<T, String>;

const PRIMITIVE_ERROR: &str = "key must be a primitive";

/// An element of a mappings file
pub struct Node<'a> {
    pub value: &'a Value,
    /// What it belongs to, the innermost first
    context: Vec<String>,
}

impl<'a> Node<'a> {
    pub fn new(value: &'a Value, context: impl Into<String>) -> Self {
        Self { value, context: vec![context.into()] }
    }

    /// For the only errors that Java gives no context
    pub fn without_context(&self) -> Self {
        Self { value: self.value, context: Vec::new() }
    }

    /// Another element with the same context
    pub fn with(&self, value: &'a Value) -> Self {
        Self { value, context: self.context.clone() }
    }

    /// The same or another element, with a more specific context
    pub fn inside(&self, value: &'a Value, context: impl Into<String>) -> Self {
        let context = std::iter::once(context.into()).chain(self.context.iter().cloned());
        Self { value, context: context.collect() }
    }

    pub fn error(&self, task: &str, error: &str) -> InvalidCustomMappingsFileException {
        let context: Vec<_> = self.context.iter().map(String::as_str).collect();
        InvalidCustomMappingsFileException::in_context(task, error, &context)
    }

    /// Reads this element, which has to be a primitive
    pub fn read<T>(&self, task: &str, reader: impl Fn(&Value) -> ReadResult<T>) -> MappingResult<T> {
        reader(self.value)
            .map_err(|error| self.error(task, &format!("{error} (node was {})", self.value)))
    }

    fn element(&self, key: &str) -> MappingResult<Option<&'a Value>> {
        match self.value {
            Value::Object(object) => Ok(object.get(key)),
            _ => Err(self.error(&key_task(key), "element was not an object")),
        }
    }

    /// Reads a primitive if there is one with this key
    pub fn optional<T>(
        &self,
        key: &str,
        reader: impl Fn(&Value) -> ReadResult<T>,
    ) -> MappingResult<Option<T>> {
        let Some(value) = self.element(key)? else { return Ok(None) };
        let task = key_task(key);
        if !is_primitive(value) {
            return Err(self.error(&task, PRIMITIVE_ERROR));
        }
        self.with(value).read(&task, reader).map(Some)
    }

    pub fn required<T>(
        &self,
        key: &str,
        reader: impl Fn(&Value) -> ReadResult<T>,
    ) -> MappingResult<T> {
        self.optional(key, reader)?
            .ok_or_else(|| self.error(&key_task(key), "key is required but was not present"))
    }

    /// Reads an array of primitives if there is one with this key
    pub fn optional_array<T>(
        &self,
        key: &str,
        reader: impl Fn(&Value) -> ReadResult<T>,
    ) -> MappingResult<Option<Vec<T>>> {
        let Some(value) = self.element(key)? else { return Ok(None) };
        let Value::Array(array) = value else {
            return Err(self.error(&key_task(key), "key must be an array"));
        };
        let items = array.iter().enumerate().map(|(index, value)| {
            let task = format!("reading object {index} in key \"{key}\"");
            if !is_primitive(value) {
                return Err(self.error(&task, PRIMITIVE_ERROR));
            }
            self.with(value).read(&task, &reader)
        });
        items.collect::<Result<_, _>>().map(Some)
    }

    /// The keys and values, once something of the object was read
    pub fn object(&self) -> MappingResult<&'a Map<String, Value>> {
        self.value.as_object().ok_or_else(|| self.error("reading element", "element was not an object"))
    }
}

fn key_task(key: &str) -> String {
    format!("reading key \"{key}\"")
}

pub fn is_primitive(value: &Value) -> bool {
    matches!(value, Value::String(_) | Value::Number(_) | Value::Bool(_))
}

/// The text of a primitive, as numbers and booleans can also be read as text
pub fn string(value: &Value) -> ReadResult<String> {
    Ok(value.as_str().map_or_else(|| value.to_string(), str::to_string))
}

pub fn non_empty_string(value: &Value) -> ReadResult<String> {
    string(value).and_then(|text| ensure(text, |text| !text.is_empty(), "string must not be empty"))
}

/// A number, which can also be written as text
pub fn double(value: &Value) -> ReadResult<f64> {
    if let Some(number) = value.as_f64() {
        return Ok(number);
    }
    let text = string(value)?;
    text.trim().parse().map_err(|_| format!("For input string: \"{text}\""))
}

pub fn float(value: &Value) -> ReadResult<f32> {
    double(value).map(|number| number as f32)
}

pub fn non_negative_double(value: &Value) -> ReadResult<f64> {
    ensure(double(value)?, |number| *number >= 0.0, "number must be non-negative")
}

pub fn positive_double(value: &Value) -> ReadResult<f64> {
    ensure(double(value)?, |number| *number > 0.0, "number must be positive")
}

pub fn bounded_float(min: f64, max: f64) -> impl Fn(&Value) -> ReadResult<f32> {
    move |value| {
        let error = format!("number must be in range [{min:?}, {max:?}]");
        ensure(double(value)?, |number| (min..=max).contains(number), &error).map(|it| it as f32)
    }
}

pub fn int(value: &Value) -> ReadResult<i32> {
    let number = double(value)?;
    let int = number as i32;
    ensure(int, |int| f64::from(*int) == number, "expected node to be an integer")
}

pub fn non_negative_int(value: &Value) -> ReadResult<i32> {
    ensure(int(value)?, |int| *int >= 0, "integer must be non-negative")
}

pub fn positive_int(value: &Value) -> ReadResult<i32> {
    ensure(int(value)?, |int| *int > 0, "integer must be positive")
}

pub fn bounded_int(min: i32, max: i32) -> impl Fn(&Value) -> ReadResult<i32> {
    move |value| {
        let error = format!("integer must be in range [{min}, {max}]");
        ensure(int(value)?, |int| (min..=max).contains(int), &error)
    }
}

/// Such as `#ff00ff`, also without the `#`
pub fn hex_int(value: &Value) -> ReadResult<i32> {
    let text = string(value)?;
    let digits = text.strip_prefix('#').unwrap_or(&text);
    i32::from_str_radix(digits, 16)
        .map_err(|_| format!("failed to parse hexadecimal string: {digits}"))
}

pub fn index(value: &Value) -> ReadResult<usize> {
    non_negative_int(value).map(|index| index as usize)
}

pub fn boolean(value: &Value) -> ReadResult<bool> {
    match value {
        Value::Bool(value) => Ok(*value),
        Value::String(text) if text == "true" => Ok(true),
        Value::String(text) if text == "false" => Ok(false),
        _ => Err("expected node to be a boolean".to_string()),
    }
}

/// Like Java's `UUID.fromString`, which wants all the dashes but no zeros in front
pub fn uuid(value: &Value) -> ReadResult<Uuid> {
    let text = non_empty_string(value)?;
    let parts: Option<Vec<_>> = text.split('-').map(|part| u64::from_str_radix(part, 16).ok()).collect();
    match parts.as_deref() {
        Some(&[a, b, c, d, e]) if text.len() <= 36 => {
            let high = (a & 0xffff_ffff) << 32 | (b & 0xffff) << 16 | c & 0xffff;
            Ok(Uuid::from_u64_pair(high, (d & 0xffff) << 48 | e & 0xffff_ffff_ffff))
        }
        _ => Err("expected a UUID such as 01234567-89ab-cdef-0123-456789abcdef".to_string()),
    }
}

/// Red, green and blue as a number, `#rrggbb` or `#aarrggbb`. The alpha doesn't matter.
pub fn color(value: &Value) -> ReadResult<[u8; 3]> {
    let color = if value.is_number() {
        int(value)? as u32
    } else {
        let text = string(value)?;
        let digits = text.strip_prefix('#').filter(|digits| matches!(digits.len(), 6 | 8));
        digits
            .and_then(|digits| u32::from_str_radix(digits, 16).ok())
            .ok_or("expected color to be an integer or a #rrggbb / #aarrggbb string")?
    };
    let [_, red, green, blue] = color.to_be_bytes();
    Ok([red, green, blue])
}

pub fn identifier(value: &Value) -> ReadResult<Identifier> {
    Identifier::parse(&non_empty_string(value)?).map_err(|error| error.to_string())
}

/// An identifier of the server owner, which can't be one of vanilla
pub fn geyser_identifier(value: &Value) -> ReadResult<Identifier> {
    let text = ensure(
        non_empty_string(value)?,
        |text| !text.starts_with("minecraft:"),
        "namespace cannot be minecraft",
    )?;
    let identifier = Identifier::parse(&text).map_err(|error| error.to_string())?;
    if !identifier.is_vanilla() {
        return Ok(identifier);
    }
    Identifier::new(GEYSER_CUSTOM_NAMESPACE, identifier.path()).map_err(|error| error.to_string())
}

pub fn tag(value: &Value) -> ReadResult<Identifier> {
    let text = non_empty_string(value)?;
    let tag = text.strip_prefix('#').ok_or("tag must start with a #")?;
    Identifier::parse(tag).map_err(|error| error.to_string())
}

pub fn creative_category(value: &Value) -> ReadResult<CreativeCategory> {
    CreativeCategory::from_name(&non_empty_string(value)?)
        .ok_or_else(|| "unknown creative category".to_string())
}

/// One of the elements of the Java enum with this name
pub fn one_of<'a, T: Copy>(
    name: &'a str,
    elements: &'a [(&str, T)],
) -> impl Fn(&Value) -> ReadResult<T> + 'a {
    move |value| {
        let text = non_empty_string(value)?.to_lowercase();
        let element = elements.iter().find(|(element, _)| *element == text);
        element.map(|(_, element)| *element).ok_or_else(|| {
            let names: Vec<_> = elements.iter().map(|(element, _)| *element).collect();
            format!("unknown element in enum {name}, must be one of [{}]", names.join(", "))
        })
    }
}

fn ensure<T>(value: T, is_valid: impl Fn(&T) -> bool, error: &str) -> ReadResult<T> {
    if is_valid(&value) { Ok(value) } else { Err(error.to_string()) }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn primitives_are_as_lenient_as_in_java() {
        assert_eq!(int(&json!(2.0)), Ok(2));
        assert_eq!(int(&json!("7")), Ok(7));
        assert!(int(&json!(2.5)).is_err() && int(&json!(3_000_000_000_i64)).is_err());
        assert_eq!(string(&json!(5)), Ok("5".to_string()));
        assert_eq!(boolean(&json!("true")), Ok(true));
        assert!(boolean(&json!(1)).is_err() && boolean(&json!("TRUE")).is_err());
        assert_eq!(tag(&json!("#swords")).unwrap().to_string(), "minecraft:swords");
        assert!(tag(&json!("swords")).is_err());
    }

    #[test]
    fn colors_are_numbers_or_hexadecimal() {
        for value in [json!(0x12_34_56), json!("#123456"), json!("#ff123456"), json!(0x12_34_56 - 0x100_0000)] {
            assert_eq!(color(&value), Ok([0x12, 0x34, 0x56]), "{value}");
        }
        for value in [json!("123456"), json!("#12345"), json!("#12345g"), json!("#1234567"), json!(1.5), json!(true)] {
            assert!(color(&value).is_err(), "{value}");
        }
    }

    #[test]
    fn uuids_need_all_their_dashes() {
        let read = |text: &str| uuid(&json!(text)).map(|it| it.to_string()).ok();
        let full = "01234567-89ab-cdef-0123-456789abcdef";
        assert_eq!(read(full).as_deref(), Some(full));
        assert_eq!(read("1-2-3-4-5").as_deref(), Some("00000001-0002-0003-0004-000000000005"));
        assert_eq!(read(&full.replace('-', "")), None);
        assert_eq!(read(&format!("{full}-1")), None);
    }

    #[test]
    fn custom_identifiers_have_their_own_namespace() {
        let read = |text: &str| geyser_identifier(&json!(text)).map(|it| it.to_string());
        assert_eq!(read("wand").unwrap(), "geyser_custom:wand");
        assert_eq!(read("my_pack:wand").unwrap(), "my_pack:wand");
        assert_eq!(read("minecraft:wand").unwrap_err(), "namespace cannot be minecraft");
    }

    #[test]
    fn errors_say_where_they_are() {
        let value = json!({ "speed": "fast", "tags": ["a", []], "nothing": null });
        let node = Node::new(&value, "item").inside(&value, "options");
        let message = |error: InvalidCustomMappingsFileException| error.message;
        assert_eq!(
            message(node.required("speed", double).unwrap_err()),
            "While reading key \"speed\" in options in item: For input string: \"fast\" \
             (node was \"fast\")"
        );
        assert_eq!(
            message(node.required("other", int).unwrap_err()),
            "While reading key \"other\" in options in item: key is required but was not present"
        );
        assert_eq!(
            message(node.optional_array("tags", string).unwrap_err()),
            "While reading object 1 in key \"tags\" in options in item: key must be a primitive"
        );
        assert!(node.optional("nothing", string).is_err());
        assert_eq!(node.optional("missing", string).unwrap(), None);
        let colors = one_of("Color", &[("red", 1), ("green", 2)]);
        assert_eq!(colors(&json!("GREEN")), Ok(2));
        assert_eq!(
            colors(&json!("blue")).unwrap_err(),
            "unknown element in enum Color, must be one of [red, green]"
        );
    }
}
