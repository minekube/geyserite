//! Hashes text components, which are JSON here
//!
//! Java reads the JSON into an Adventure component first and hashes that. What Adventure's
//! `GsonComponentSerializer` doesn't keep is left out here as well.
//!
//! Ported from: org/geysermc/geyser/item/hashing/ComponentHasher.java
//! Ported from: org/geysermc/geyser/item/hashing/data/ComponentPosHasher.java
//! Ported from: org/geysermc/geyser/item/hashing/data/NbtComponentType.java
//! Ported from: org/geysermc/geyser/item/hashing/data/ObjectContentsType.java

use geyserite_protocol_java::data::component_from_json;
use serde_json::{Map, Value};
use uuid::Uuid;

use super::encoder::{int_array, key, HashCode, MinecraftHash};
use super::map_hasher::MapHasher;
use super::registry_hasher::java_decimal;

const DECORATIONS: [&str; 5] = ["bold", "italic", "underlined", "strikethrough", "obfuscated"];

const COLORS: [&str; 16] = [
    "black", "dark_blue", "dark_green", "dark_aqua", "dark_red", "dark_purple", "gold", "gray",
    "dark_gray", "blue", "green", "aqua", "red", "light_purple", "yellow", "white",
];

/// `None` if it is no valid component
pub fn text_component(json: &str) -> Option<HashCode> {
    match component_from_json(json) {
        Some(value) => component(&value),
        None => Some(json.hash_code()),
    }
}

fn component(value: &Value) -> Option<HashCode> {
    let object = to_object(value)?;
    let content = content(&object)?;
    let mut map = style(&object)?;

    let mut children = Vec::new();
    if let Some(extra) = object.get("extra") {
        for child in extra.as_array()? {
            let child = component(child)?;
            // Adventure drops empty children
            if child != "".hash_code() {
                children.push(child);
            }
        }
    }
    match content {
        Content::Text(text) if map.is_empty() && children.is_empty() => Some(text.hash_code()),
        Content::Text(text) => Some(map.accept("text", text).list("extra", children).build()),
        Content::Other(content) => {
            map = map.extend(content);
            Some(map.list("extra", children).build())
        }
    }
}

/// The first component of an array is the parent of the others
fn to_object(value: &Value) -> Option<Map<String, Value>> {
    match value {
        Value::Object(object) => Some(object.clone()),
        Value::Array(components) => {
            let (first, others) = components.split_first()?;
            let mut parent = to_object(first)?;
            let children = parent.entry("extra").or_insert_with(|| Value::Array(Vec::new()));
            children.as_array_mut()?.extend(others.iter().cloned());
            Some(parent)
        }
        _ => Some(Map::from_iter([("text".to_string(), Value::String(string(value)?))])),
    }
}

fn string(value: &Value) -> Option<String> {
    match value {
        Value::String(string) => Some(string.clone()),
        Value::Number(_) | Value::Bool(_) => Some(value.to_string()),
        _ => None,
    }
}

enum Content {
    Text(String),
    Other(MapHasher),
}

fn content(object: &Map<String, Value>) -> Option<Content> {
    let field = |name: &str| object.get(name).and_then(Value::as_str);
    let flag = |name: &str| object.get(name).and_then(Value::as_bool);
    let separator = || match object.get("separator") {
        Some(separator) => component(separator).map(Some),
        None => Some(None),
    };
    let map = MapHasher::new();

    if let Some(text) = object.get("text") {
        return Some(Content::Text(string(text)?));
    }
    let map = if let Some(translate) = field("translate") {
        let arguments: Option<Vec<_>> = match object.get("with") {
            Some(arguments) => arguments.as_array()?.iter().map(component).collect(),
            None => Some(Vec::new()),
        };
        map.accept("translate", translate)
            .nullable("fallback", object.get("fallback").and_then(string))
            .list("with", arguments?)
    } else if let Some(score) = object.get("score") {
        let score = MapHasher::new()
            .accept("name", score.get("name")?.as_str()?)
            .accept("objective", score.get("objective")?.as_str()?);
        map.accept("score", score.build())
    } else if let Some(selector) = field("selector") {
        map.accept("selector", selector).nullable("separator", separator()?)
    } else if let Some(keybind) = field("keybind") {
        map.accept("keybind", keybind)
    } else if let Some(nbt) = field("nbt") {
        let map = map
            .accept("nbt", nbt)
            .optional("interpret", flag("interpret").unwrap_or(false), false)
            .nullable("separator", separator()?);
        if let Some(block) = field("block") {
            map.accept("block", block_position(block)?)
        } else if let Some(entity) = field("entity") {
            map.accept("entity", entity)
        } else {
            map.accept("storage", key(field("storage")?))
        }
    } else if let Some(sprite) = field("sprite") {
        map.optional("atlas", key(field("atlas").unwrap_or("blocks")), key("blocks"))
            .accept("sprite", key(sprite))
    } else {
        map.accept("player", player_profile(object.get("player")?)?)
            .optional("hat", flag("hat").unwrap_or(true), true)
    };
    Some(Content::Other(map))
}

/// Local coordinates are always written with their decimals
fn block_position(position: &str) -> Option<String> {
    if !position.starts_with('^') {
        return Some(position.to_string());
    }
    let coordinates: Option<Vec<_>> = position
        .split(' ')
        .map(|coordinate| Some(format!("^{}", java_decimal(coordinate.strip_prefix('^')?.parse::<f64>().ok()?))))
        .collect();
    Some(coordinates?.join(" "))
}

fn player_profile(player: &Value) -> Option<HashCode> {
    if let Some(name) = player.as_str() {
        return Some(MapHasher::new().accept("name", name).build());
    }
    let player = player.as_object()?;
    let id = match player.get("id") {
        Some(id) => Some(uuid(id)?),
        None => None,
    };
    let mut properties = Vec::new();
    match player.get("properties") {
        Some(Value::Array(list)) => {
            for property in list {
                properties.push(
                    MapHasher::new()
                        .accept("name", property.get("name")?.as_str()?)
                        .accept("value", property.get("value")?.as_str()?)
                        .nullable("signature", property.get("signature").and_then(Value::as_str))
                        .build(),
                );
            }
        }
        Some(Value::Object(map)) => {
            for (name, values) in map {
                for value in values.as_array()? {
                    let property = MapHasher::new().accept("name", name).accept("value", value.as_str()?);
                    properties.push(property.build());
                }
            }
        }
        _ => {}
    }
    Some(
        MapHasher::new()
            .nullable("name", player.get("name").and_then(Value::as_str))
            .nullable("id", id)
            .list("properties", properties)
            .nullable("texture", player.get("texture").and_then(Value::as_str).map(key))
            .build(),
    )
}

/// UUIDs are the four integers they consist of
pub fn hash_uuid(uuid: Uuid) -> HashCode {
    let bits = uuid.as_u128();
    int_array(&[96, 64, 32, 0].map(|shift| (bits >> shift) as i32))
}

fn uuid(value: &Value) -> Option<HashCode> {
    match value {
        Value::Array(parts) => {
            let parts: Option<Vec<_>> =
                parts.iter().map(|part| part.as_i64().map(|part| part as i32)).collect();
            Some(int_array(&parts.filter(|parts| parts.len() == 4)?))
        }
        value => Uuid::parse_str(value.as_str()?).ok().map(hash_uuid),
    }
}

fn style(object: &Map<String, Value>) -> Option<MapHasher> {
    let mut map = MapHasher::new();
    for decoration in DECORATIONS {
        let active = match object.get(decoration) {
            Some(Value::Bool(active)) => *active,
            Some(Value::String(active)) => active.eq_ignore_ascii_case("true"),
            Some(Value::Number(active)) => active.to_string() == "1",
            Some(_) => return None,
            None => continue,
        };
        map = map.accept(decoration, active);
    }
    if let Some(color) = object.get("color") {
        let color = color.as_str()?;
        if let Some(hex) = color.strip_prefix('#') {
            let color = u32::from_str_radix(hex, 16).ok()? & 0xFF_FFFF;
            map = map.accept("color", format!("#{color:06x}"));
        } else if COLORS.contains(&color) {
            map = map.accept("color", color);
        } else if DECORATIONS.contains(&color) {
            map = map.accept(color, true);
        } else if color != "reset" {
            return None;
        }
    }
    let shadow_color = match object.get("shadow_color") {
        Some(color) => Some(shadow_color(color)?),
        None => None,
    };
    map = map
        .nullable("shadow_color", shadow_color)
        .nullable("insertion", object.get("insertion").and_then(Value::as_str))
        .nullable("font", object.get("font").and_then(Value::as_str).map(key));
    if let Some(event) = object.get("click_event").or_else(|| object.get("clickEvent")) {
        map = map.nullable("click_event", click_event(event.as_object()?));
    }
    if let Some(event) = object.get("hover_event").or_else(|| object.get("hoverEvent")) {
        map = map.nullable("hover_event", hover_event(event.as_object()?)?);
    }
    Some(map)
}

fn shadow_color(color: &Value) -> Option<i32> {
    let Some(channels) = color.as_array() else {
        return color.as_i64().map(|color| color as i32);
    };
    let [red, green, blue, alpha] = channels.as_slice() else {
        return None;
    };
    let channel = |value: &Value| Some((value.as_f64()? as f32 * 255.0) as i32 & 0xFF);
    Some(channel(alpha)? << 24 | channel(red)? << 16 | channel(green)? << 8 | channel(blue)?)
}

/// `None` if Adventure ignores the event
fn click_event(event: &Map<String, Value>) -> Option<HashCode> {
    let action = event.get("action")?.as_str()?;
    let map = MapHasher::new().accept("action", action);
    let field = match action {
        "open_url" => "url",
        "run_command" | "suggest_command" => "command",
        "copy_to_clipboard" => "value",
        "change_page" => {
            let page = event.get("page")?;
            let page = page.as_i64().or_else(|| page.as_str()?.parse().ok())?;
            return Some(map.accept("page", page as i32).build());
        }
        // Java can't hash its data
        "custom" => return event.get("id").map(|_| map.build()),
        _ => return None,
    };
    let value = event.get(field).or_else(|| event.get("value"))?;
    Some(map.accept(field, value.as_str()?).build())
}

/// `Some(None)` if Adventure ignores the event
fn hover_event(event: &Map<String, Value>) -> Option<Option<HashCode>> {
    let Some(action) = event.get("action").and_then(Value::as_str) else {
        return Some(None);
    };
    let map = MapHasher::new().accept("action", action);
    let contents = event.get("contents");
    let is_empty = |value: &Value| match value {
        Value::Null => true,
        Value::Array(values) => values.is_empty(),
        Value::Object(values) => values.is_empty(),
        _ => false,
    };
    if action == "show_text" {
        return Some(match contents.or_else(|| event.get("value")).filter(|text| !is_empty(text)) {
            Some(text) => Some(map.accept("value", component(text)?).build()),
            None => None,
        });
    }
    let event = match contents {
        Some(contents) if is_empty(contents) => return Some(None),
        Some(contents) => contents.as_object()?,
        // The format of older versions, which only works with texts
        None if event.contains_key("value") => return Some(None),
        None => event,
    };
    let text = |name: &str| event.get(name).and_then(Value::as_str);
    match action {
        "show_item" => {
            let count = event.get("count").and_then(Value::as_i64).unwrap_or(1) as i32;
            Some(Some(map.accept("id", key(text("id")?)).accept("count", count).build()))
        }
        "show_entity" => {
            // The ID was the UUID before 1.21.5
            let id_is_uuid = event.get("id").and_then(uuid);
            let id = match id_is_uuid {
                Some(uuid) => uuid,
                None => uuid(event.get("uuid")?)?,
            };
            let entity_type = text("type").or_else(|| text("id").filter(|_| id_is_uuid.is_none()))?;
            let name = match event.get("name") {
                Some(name) => Some(component(name)?),
                None => None,
            };
            Some(Some(
                map.accept("id", key(entity_type)).accept("uuid", id).nullable("name", name).build(),
            ))
        }
        _ => Some(None),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn hash(value: Value) -> HashCode {
        text_component(&value.to_string()).unwrap()
    }

    fn map(entries: &[(&str, HashCode)]) -> HashCode {
        entries.iter().fold(MapHasher::new(), |map, (key, value)| map.accept(key, *value)).build()
    }

    #[test]
    fn text_without_anything_else_is_a_string() {
        assert_eq!(hash(json!("text")), "text".hash_code());
        assert_eq!(hash(json!({"text": "text"})), "text".hash_code());
        assert_eq!(hash(json!({"text": "text", "extra": [""]})), "text".hash_code());
        assert_eq!(hash(json!(5)), "5".hash_code());
        assert_eq!(text_component("no json").unwrap(), "no json".hash_code());
        // As deep as NBT can be
        let nested = format!("{}5{}", r#"{"text":"","extra":["#.repeat(256), "]}".repeat(256));
        assert_ne!(text_component(&nested).unwrap(), nested.hash_code());
    }

    #[test]
    fn arrays_append_to_their_first_component() {
        assert_eq!(hash(json!(["a", "b", {"text": "c", "bold": true}])), hash(json!({
            "text": "a", "extra": ["b", {"text": "c", "bold": 1}],
        })));
    }

    #[test]
    fn events_only_keep_what_adventure_reads() {
        let action = |name: &str| ("action", name.hash_code());
        let event = |event: Value| hash(json!({"text": "", "click_event": event}));
        let expected = |fields: &[(&str, HashCode)]| {
            map(&[("text", "".hash_code()), ("click_event", map(fields))])
        };
        assert_eq!(
            event(json!({"action": "open_url", "url": "https://minekube.com"})),
            expected(&[action("open_url"), ("url", "https://minekube.com".hash_code())])
        );
        assert_eq!(
            event(json!({"action": "change_page", "page": 42})),
            expected(&[action("change_page"), ("page", 42.hash_code())])
        );
        assert_eq!(
            event(json!({"action": "custom", "id": "a:b", "payload": {"c": 1}})),
            expected(&[action("custom")])
        );
        assert_eq!(event(json!({"action": "show_dialog", "dialog": "a:b"})), "".hash_code());
    }

    #[test]
    fn hovered_things() {
        let event = |event: Value| hash(json!({"text": "", "hover_event": event}));
        let expected = |fields: &[(&str, HashCode)]| {
            map(&[("text", "".hash_code()), ("hover_event", map(fields))])
        };
        assert_eq!(
            event(json!({"action": "show_item", "id": "diamond", "count": 24, "components": {}})),
            expected(&[
                ("action", "show_item".hash_code()),
                ("id", "minecraft:diamond".hash_code()),
                ("count", 24.hash_code()),
            ])
        );
        let entity = expected(&[
            ("action", "show_entity".hash_code()),
            ("id", "minecraft:husk".hash_code()),
            ("uuid", int_array(&[1, 2, 3, -1])),
            ("name", "Bob".hash_code()),
        ]);
        let uuid = "00000001-0000-0002-0000-0003ffffffff";
        assert_eq!(
            event(json!({"action": "show_entity", "id": "minecraft:husk", "uuid": uuid, "name": "Bob"})),
            entity
        );
        assert_eq!(
            event(json!({"action": "show_entity", "id": "minecraft:husk", "uuid": [1, 2, 3, -1], "name": "Bob"})),
            entity
        );
        assert_eq!(
            event(json!({"action": "show_entity", "contents": {"type": "husk", "id": uuid, "name": "Bob"}})),
            entity
        );
    }

    #[test]
    fn other_contents() {
        let string = |text: &str| text.hash_code();
        assert_eq!(
            hash(json!({"score": {"name": "Bob", "objective": "mined"}})),
            map(&[("score", map(&[("name", string("Bob")), ("objective", string("mined"))]))])
        );
        assert_eq!(
            hash(json!({"nbt": "path", "interpret": false, "separator": "|", "block": "^1 ^7 ^-0.5"})),
            map(&[("nbt", string("path")), ("separator", string("|")), ("block", string("^1.0 ^7.0 ^-0.5"))])
        );
        assert_eq!(
            hash(json!({"sprite": "block/netherite"})),
            map(&[("sprite", string("minecraft:block/netherite"))])
        );
        assert_eq!(
            hash(json!({"player": "Bob", "hat": false})),
            map(&[("player", map(&[("name", string("Bob"))])), ("hat", false.hash_code())])
        );
    }

    #[test]
    fn invalid_components_have_no_hash() {
        assert_eq!(text_component(r#"{"color": "red"}"#), None);
        assert_eq!(text_component(r#"{"text": "", "color": "none"}"#), None);
        assert_eq!(text_component("[]"), None);
    }
}
