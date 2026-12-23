//! NBT Component Serializer
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/codec/NbtComponentSerializer.java
//! Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/codec/NbtComponentSerializer.java
//!
//! Java sends text components as NBT. The rest of Geyserite works with their JSON text, so this
//! converts between the two. Adapted from ViaVersion's ComponentConverter.

use std::collections::HashMap;

use nbtx::Value as NbtValue;
use serde_json::{Map, Value as Json};
use uuid::Uuid;

/// Keys that represent boolean values in NBT (stored as byte)
const BOOLEAN_TYPES: &[&str] =
    &["interpret", "bold", "italic", "underlined", "strikethrough", "obfuscated"];

/// Component type mappings (order matters)
const COMPONENT_TYPES: &[(&str, &str)] = &[
    ("text", "text"),
    ("translatable", "translate"),
    ("score", "score"),
    ("selector", "selector"),
    ("keybind", "keybind"),
    ("nbt", "nbt"),
];

/// Utility for converting between JSON text components and NBT format
pub struct NbtComponentSerializer;

impl NbtComponentSerializer {
    /// Convert the NBT of a text component to its JSON text
    pub fn tag_component_to_json(tag: &NbtValue) -> String {
        convert_to_json(None, tag).to_string()
    }

    /// Convert the JSON text of a component to NBT. Text that is no JSON is a plain string.
    pub fn json_component_to_tag(json: &str) -> NbtValue {
        match serde_json::from_str(json) {
            Ok(json) => convert_to_tag(&json),
            Err(_) => NbtValue::String(json.to_string()),
        }
    }
}

fn convert_to_tag(element: &Json) -> NbtValue {
    match element {
        Json::Object(object) => {
            let mut tag: HashMap<_, _> = object
                .iter()
                .map(|(key, value)| {
                    let mut converted = convert_to_tag(value);
                    if key == "contents" {
                        // Store show_entity id as int array instead of uuid string
                        if let NbtValue::Compound(entity) = &mut converted {
                            if let Some(NbtValue::String(id)) = entity.get("id") {
                                if let Ok(uuid) = Uuid::parse_str(id) {
                                    entity.insert("id".into(), NbtValue::IntArray(to_int_array(uuid)));
                                }
                            }
                        }
                    }
                    (key.clone(), converted)
                })
                .collect();
            if !object.contains_key("type") {
                if let Some((name, _)) =
                    COMPONENT_TYPES.iter().find(|(_, field)| object.contains_key(*field))
                {
                    tag.insert("type".into(), NbtValue::String(name.to_string()));
                }
            }
            NbtValue::Compound(tag)
        }
        Json::Array(array) => {
            let tags: Vec<_> = array.iter().map(convert_to_tag).collect();
            let same_type = tags
                .windows(2)
                .all(|pair| std::mem::discriminant(&pair[0]) == std::mem::discriminant(&pair[1]));
            if same_type {
                return NbtValue::List(tags);
            }
            // Lists hold one type of tag, so wrap everything that is not a compound yet
            NbtValue::List(tags.into_iter().map(wrap_in_compound).collect())
        }
        Json::String(string) => NbtValue::String(string.clone()),
        Json::Bool(value) => NbtValue::Byte(*value as i8),
        Json::Number(number) => match (number.as_i64(), number.as_f64()) {
            (Some(value), _) => {
                i32::try_from(value).map_or(NbtValue::Long(value), NbtValue::Int)
            }
            (None, value) => NbtValue::Double(value.unwrap_or_default()),
        },
        Json::Null => NbtValue::String(String::new()),
    }
}

fn wrap_in_compound(tag: NbtValue) -> NbtValue {
    let (text, extra) = match tag {
        NbtValue::Compound(_) => return tag,
        NbtValue::List(_) => (String::new(), Some(tag)),
        NbtValue::String(text) => (text, None),
        number => (convert_to_json(None, &number).to_string(), None),
    };
    let mut compound = HashMap::from([
        ("type".to_string(), NbtValue::String("text".to_string())),
        ("text".to_string(), NbtValue::String(text)),
    ]);
    if let Some(extra) = extra {
        compound.insert("extra".to_string(), extra);
    }
    NbtValue::Compound(compound)
}

fn convert_to_json(key: Option<&str>, tag: &NbtValue) -> Json {
    let number = |value: i64| {
        if key.is_some_and(|key| BOOLEAN_TYPES.contains(&key)) {
            // Booleans don't have a direct representation in nbt
            return Json::Bool(value as i8 != 0);
        }
        Json::from(value)
    };
    match tag {
        NbtValue::Compound(map) => {
            let mut object = Map::new();
            for (key, value) in map {
                let mut converted = convert_to_json(Some(key), value);
                if let (true, NbtValue::Compound(entity), Json::Object(target)) =
                    (key == "contents", value, &mut converted)
                {
                    // Back to a UUID string
                    if let Some(NbtValue::IntArray(id)) = entity.get("id") {
                        target.insert("id".into(), Json::String(from_int_array(id).to_string()));
                    }
                }
                // "":1 is a valid tag, but not a valid json component
                let key = if key.is_empty() { "text" } else { key };
                object.insert(key.to_string(), converted);
            }
            remove_component_type(&mut object);
            Json::Object(object)
        }
        NbtValue::List(list) => list.iter().map(|entry| convert_to_json(None, entry)).collect(),
        NbtValue::String(string) => Json::String(string.clone()),
        NbtValue::Byte(value) => number(*value as i64),
        NbtValue::Short(value) => number(*value as i64),
        NbtValue::Int(value) => number(*value as i64),
        NbtValue::Long(value) => number(*value),
        NbtValue::Float(value) => Json::from(*value),
        NbtValue::Double(value) => Json::from(*value),
        NbtValue::ByteArray(array) => array.iter().map(|value| Json::from(*value)).collect(),
        NbtValue::IntArray(array) => array.iter().map(|value| Json::from(*value)).collect(),
        NbtValue::LongArray(array) => array.iter().map(|value| Json::from(*value)).collect(),
    }
}

fn remove_component_type(object: &mut Map<String, Json>) {
    let Some(Json::String(component_type)) = object.remove("type") else {
        return;
    };
    // Remove the other fields
    for (name, field) in COMPONENT_TYPES {
        if *name != component_type {
            object.remove(*field);
        }
    }
}

fn from_int_array(parts: &[i32]) -> Uuid {
    let [a, b, c, d] = parts else {
        return Uuid::nil();
    };
    let join = |high: &i32, low: &i32| (*high as u32 as u64) << 32 | *low as u32 as u64;
    Uuid::from_u64_pair(join(a, b), join(c, d))
}

fn to_int_array(uuid: Uuid) -> Vec<i32> {
    let bits = uuid.as_u128();
    [96, 64, 32, 0].iter().map(|shift| (bits >> shift) as i32).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn compound<const N: usize>(entries: [(&str, NbtValue); N]) -> NbtValue {
        NbtValue::Compound(entries.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    }

    fn string(value: &str) -> NbtValue {
        NbtValue::String(value.to_string())
    }

    fn json(tag: &NbtValue) -> Json {
        serde_json::from_str(&NbtComponentSerializer::tag_component_to_json(tag)).unwrap()
    }

    #[test]
    fn plain_text_is_a_string() {
        assert_eq!(NbtComponentSerializer::tag_component_to_json(&string("a \"b\"\u{1}")), r#""a \"b\"\u0001""#);
    }

    #[test]
    fn a_translation_keeps_its_arguments_and_loses_its_type() {
        let tag = compound([
            ("type", string("translatable")),
            ("translate", string("multiplayer.player.joined")),
            ("color", string("yellow")),
            ("bold", NbtValue::Byte(1)),
            ("with", NbtValue::List(vec![compound([("", string("Alex"))]), compound([("text", string("!"))])])),
        ]);
        assert_eq!(
            json(&tag),
            serde_json::json!({
                "translate": "multiplayer.player.joined",
                "color": "yellow",
                "bold": true,
                "with": [{"text": "Alex"}, {"text": "!"}],
            })
        );
    }

    #[test]
    fn a_hovered_entity_gets_its_uuid_back() {
        let id = "f47ac10b-58cc-4372-a567-0e02b2c3d479";
        let text = format!(r#"{{"contents":{{"id":"{id}"}}}}"#);
        let tag = NbtComponentSerializer::json_component_to_tag(&text);
        let NbtValue::Compound(map) = &tag else { panic!() };
        let NbtValue::Compound(entity) = &map["contents"] else { panic!() };
        assert!(matches!(entity["id"], NbtValue::IntArray(_)));
        assert_eq!(json(&tag)["contents"]["id"], id);
    }

    #[test]
    fn mixed_lists_become_lists_of_compounds() {
        let tag = NbtComponentSerializer::json_component_to_tag(r#"["a",{"text":"b"}]"#);
        assert_eq!(json(&tag), serde_json::json!([{"text": "a"}, {"text": "b"}]));
    }
}
