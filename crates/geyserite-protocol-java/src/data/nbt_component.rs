//! Text components in NBT
//!
//! Ported from: org/geysermc/adventure/text/serializer/nbt/NbtComponentSerializerImpl.java
//! Ported from: org/geysermc/adventure/text/serializer/nbt/StyleSerializerImpl.java
//! Ported from: org/geysermc/adventure/text/serializer/nbt/ClickEventSerializerImpl.java
//! Ported from: org/geysermc/adventure/text/serializer/nbt/HoverEventSerializerImpl.java
//! Ported from: org/geysermc/adventure/text/serializer/nbt/ResolvableProfileSerializerImpl.java
//! Ported from: org/geysermc/adventure/text/serializer/nbt/HeterogeneousNbtList.java
//! Ported from: org/geysermc/adventure/text/serializer/nbt/NbtUtil.java
//! Link: https://github.com/GeyserMC/MCProtocolLib/tree/feature/26.4/text-serializer-nbt
//!
//! Java sends text components as NBT. The rest of Geyserite works with their JSON text, so this
//! converts between the two. Both have the same fields; only what a component of adventure can
//! hold is kept. What adventure refuses is an error here too, and then the whole packet is left out.

use std::borrow::Cow;
use std::collections::HashMap;

use nbtx::Value as Nbt;
use serde::Deserialize;
use serde_json::{Map, Value as Json};
use uuid::Uuid;

use super::component::nbt_type_name;
use super::link::is_link;
use crate::error::{JavaProtocolError, Result};
use crate::memory;

type Compound = HashMap<String, Nbt>;
type Object = Map<String, Json>;

const DECORATIONS: [&str; 5] = ["bold", "italic", "underlined", "strikethrough", "obfuscated"];

const NAMED_COLORS: [&str; 16] = [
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

/// Utility for converting between JSON text components and NBT format
pub struct NbtComponentSerializer;

impl NbtComponentSerializer {
    /// Convert the NBT of a text component to its JSON text
    pub fn tag_component_to_json(tag: &Nbt) -> Result<String> {
        let mut json = Vec::new();
        if write_simple(tag, &mut json) {
            return String::from_utf8(json).map_err(|error| self::error(error.to_string()));
        }
        memory::temporary(|| Ok(deserialize(tag)?.to_string()))
    }

    /// The color and the decorations of the NBT of a style. Everything else in it is ignored, also a color that
    /// doesn't exist.
    ///
    /// Ported from: `MessageTranslator.getStyleFromNbtMap` of Geyser
    pub fn tag_style_to_json(tag: &Nbt) -> Object {
        let mut style = Object::new();
        let Nbt::Compound(map) = tag else { return style };
        if let Some(Ok(color)) = get_string(map, "color").map(deserialize_color) {
            put(&mut style, "color", color.into());
        }
        put_decorations(map, &mut style);
        style
    }

    /// The element of a list whose elements have different types. NBT itself can't store such a
    /// list, so Java Edition wraps some of them in a compound with an empty key.
    ///
    /// Ported from: `HeterogeneousNbtList.tryUnwrap`
    pub fn unwrap_list_element(tag: &Nbt) -> &Nbt {
        match tag {
            Nbt::Compound(map) if map.len() == 1 => map.get("").unwrap_or(tag),
            _ => tag,
        }
    }

    /// Convert the JSON text of a component to NBT. Text that is no JSON is a plain string.
    pub fn json_component_to_tag(json: &str) -> Nbt {
        match component_from_json::<Json>(json) {
            Some(json) => serialize(&json),
            None => Nbt::String(json.to_string()),
        }
    }
}

/// Parses a component in JSON.
///
/// serde stops at 128 levels, and every `extra` takes two. In Java components are NBT, which can
/// have 513 levels.
pub fn component_from_json<'a, T: Deserialize<'a>>(json: &'a str) -> Option<T> {
    const MAX_LEVELS: usize = 513;
    let (mut levels, mut in_text, mut escaped) = (0usize, false, false);
    for byte in json.bytes() {
        match byte {
            _ if escaped => escaped = false,
            b'\\' => escaped = true,
            b'"' => in_text = !in_text,
            b'{' | b'[' if !in_text => levels += 1,
            b'}' | b']' if !in_text => levels = levels.saturating_sub(1),
            _ => {}
        }
        if levels > MAX_LEVELS {
            return None;
        }
    }
    let mut deserializer = serde_json::Deserializer::from_str(json);
    deserializer.disable_recursion_limit();
    let component = T::deserialize(&mut deserializer).ok()?;
    deserializer.end().ok()?;
    Some(component)
}

/// Counts JSON values, for which a growing list can have twice the room
fn count_values(count: usize) -> Result<()> {
    Ok(memory::spend(count.saturating_mul(2 * size_of::<Json>()))?)
}

/// Counts an object, which has room for 11 fields as soon as it has one
fn count_object(fields: usize) -> Result<()> {
    Ok(memory::spend(fields.div_ceil(11) * 11 * size_of::<(String, Json)>())?)
}

fn error(message: String) -> JavaProtocolError {
    JavaProtocolError::Decoding(message)
}

fn invalid(kind: &str, tag: &Nbt) -> JavaProtocolError {
    error(format!("Don't know how to parse {kind}: {}", nbt_type_name(tag)))
}

/// Writes what [`deserialize`] would give for a component that is only a text with a color, decorations and
/// more of these, without building it. Nearly all texts are, and some change many times a second. Returns
/// whether it is one, otherwise nothing can be done with what was written.
fn write_simple(tag: &Nbt, json: &mut Vec<u8>) -> bool {
    let write_text = |text: &str, json: &mut Vec<u8>| serde_json::to_writer(json, text).is_ok();
    let map = match tag {
        Nbt::String(text) => return write_text(text, json),
        Nbt::Compound(map) => map,
        _ => return false,
    };
    let Some(text) = get_string(map, "text") else { return false };
    if map.keys().any(|key| !matches!(key.as_str(), "text" | "extra" | "color") && !DECORATIONS.contains(&key.as_str()))
    {
        return false;
    }
    let color = match get_string(map, "color").map(deserialize_color) {
        Some(Err(_)) => return false,
        color => color.and_then(Result::ok),
    };
    let mut is_first = true;
    let mut next_field = |key: &str, json: &mut Vec<u8>| {
        json.push(if std::mem::take(&mut is_first) { b'{' } else { b',' });
        json.push(b'"');
        json.extend_from_slice(key.as_bytes());
        json.extend_from_slice(b"\":");
    };
    // In the order in which a map writes them
    for key in ["bold", "color", "extra", "italic", "obfuscated", "strikethrough", "text", "underlined"] {
        match key {
            "text" => {
                next_field(key, json);
                if !write_text(text, json) {
                    return false;
                }
            }
            "color" => {
                let Some(color) = &color else { continue };
                next_field(key, json);
                if !write_text(color, json) {
                    return false;
                }
            }
            "extra" => {
                let mut extra = get_list(map, key).peekable();
                if extra.peek().is_none() {
                    continue;
                }
                next_field(key, json);
                for (index, child) in extra.enumerate() {
                    json.push(if index == 0 { b'[' } else { b',' });
                    if !write_simple(child, json) {
                        return false;
                    }
                }
                json.push(b']');
            }
            decoration => {
                let Some(value) = get_bool(map, decoration) else { continue };
                next_field(key, json);
                json.extend_from_slice(if value { b"true" } else { b"false" });
            }
        }
    }
    json.push(b'}');
    true
}

/// A component inside of another one, and the field it is in
type Inner<'a> = Option<(&'static str, &'a Nbt)>;

/// NBT has up to 513 levels, and each level of a component needs the stack of this and of
/// [`deserialize_component`] once more. So everything that isn't nested is read elsewhere.
fn deserialize(tag: &Nbt) -> Result<Json> {
    count_values(1)?;
    match tag {
        Nbt::List(list) => deserialize_list(list),
        Nbt::Compound(map) => deserialize_component(map),
        tag => deserialize_text(tag),
    }
}

fn deserialize_text(tag: &Nbt) -> Result<Json> {
    match tag {
        Nbt::String(text) => Ok(Json::String(text.clone())),
        _ => Err(invalid("component", tag)),
    }
}

/// Vanilla takes the first element in the list and appends the rest of them to that. Vanilla also
/// refuses to accept empty lists.
fn deserialize_list(list: &[Nbt]) -> Result<Json> {
    let mut components = Vec::new();
    for tag in list {
        components.push(deserialize(NbtComponentSerializer::unwrap_list_element(tag))?);
    }
    append_to_first(components)
}

fn deserialize_component(map: &Compound) -> Result<Json> {
    let (mut component, inner) = deserialize_content(map)?;
    if let Some((field, tag)) = inner {
        put(&mut component, field, deserialize(tag)?);
    }
    if component.contains_key("translate") {
        let mut arguments = Vec::new();
        for tag in get_list(map, "with") {
            arguments.push(deserialize_argument(tag)?);
        }
        put_list(&mut component, "with", arguments);
    }
    let mut extra = Vec::new();
    for tag in get_list(map, "extra") {
        extra.push(deserialize(tag)?);
    }
    put_list(&mut component, "extra", extra);
    deserialize_style(map, &mut component)?;
    deserialize_hover_event(map, &mut component)?;
    Ok(Json::Object(component))
}

fn put(object: &mut Object, field: &str, value: Json) {
    object.insert(field.to_string(), value);
}

fn put_list(object: &mut Object, field: &str, values: Vec<Json>) {
    if !values.is_empty() {
        put(object, field, values.into());
    }
}

fn append_to_first(mut components: Vec<Json>) -> Result<Json> {
    if components.is_empty() {
        return Err(error("Don't know how to parse component: an empty list".into()));
    }
    let first = components.remove(0);
    Ok(append(first, components))
}

/// Appends children to a component
fn append(component: Json, children: Vec<Json>) -> Json {
    if children.is_empty() {
        return component;
    }
    let mut component = match component {
        Json::Object(component) => component,
        text => Object::from_iter([("text".to_string(), text)]),
    };
    match component.get_mut("extra") {
        Some(Json::Array(extra)) => extra.extend(children),
        _ => {
            component.insert("extra".to_string(), children.into());
        }
    }
    Json::Object(component)
}

/// What the component shows, without the component inside of it. If there are several contents, the
/// order in which Vanilla looks for them decides.
fn deserialize_content(map: &Compound) -> Result<(Object, Inner<'_>)> {
    count_object(1)?;
    let mut content = Object::new();
    let mut inner = None;
    let mut put = |key: &str, value: Json| content.insert(key.to_string(), value);
    if let Some(text) = get_string(map, "text") {
        put("text", text.into());
    } else if let Some(translate) = get_string(map, "translate") {
        put("translate", translate.into());
        if let Some(fallback) = get_string(map, "fallback") {
            put("fallback", fallback.into());
        }
    } else if let Some(keybind) = get_string(map, "keybind") {
        put("keybind", keybind.into());
    } else if let Some(Nbt::Compound(score)) = map.get("score") {
        count_object(1)?;
        let mut parts = Object::new();
        for part in ["name", "objective"] {
            let value = get_string(score, part).ok_or_else(|| error(format!("Score without {part}")))?;
            parts.insert(part.to_string(), value.into());
        }
        put("score", parts.into());
    } else if let Some(selector) = get_string(map, "selector") {
        put("selector", selector.into());
        inner = map.get("separator").map(|separator| ("separator", separator));
    } else if let Some(path) = get_string(map, "nbt") {
        put("nbt", path.into());
        let flags = ["interpret", "plain"].map(|flag| (flag, get_bool(map, flag) == Some(true)));
        // Ported from: `AbstractNBTComponentBuilder.checkInterpretPlainState` of adventure
        if flags.iter().all(|(_, value)| *value) {
            return Err(error("Cannot have `interpret` and `plain` set to `true` at the same time".into()));
        }
        for (flag, _) in flags.into_iter().filter(|(_, value)| *value) {
            put(flag, true.into());
        }
        inner = map.get("separator").map(|separator| ("separator", separator));
        if let Some(entity) = get_string(map, "entity") {
            put("entity", entity.into());
        } else if let Some(block) = get_string(map, "block") {
            put("block", block.into());
        } else if let Some(storage) = get_string(map, "storage") {
            put("storage", key(storage)?.into());
        } else {
            return Err(error("Don't know how to parse an NBT component without a source".into()));
        }
    } else if let Some(sprite) = get_string(map, "sprite") {
        put("sprite", key(sprite)?.into());
        if let Some(atlas) = get_string(map, "atlas") {
            put("atlas", key(atlas)?.into());
        }
        inner = map.get("fallback").map(|fallback| ("fallback", fallback));
    } else if let Some(player) = map.get("player") {
        put("player", deserialize_profile(player)?);
        if get_bool(map, "hat") == Some(false) {
            put("hat", false.into());
        }
        inner = map.get("fallback").map(|fallback| ("fallback", fallback));
    } else {
        return Err(error(format!("Don't know how to parse a component of {} other fields", map.len())));
    }
    Ok((content, inner))
}

/// The arguments of a translation can also be numbers
fn deserialize_argument(tag: &Nbt) -> Result<Json> {
    count_values(1)?;
    match deserialize_number(tag) {
        Some(number) => Ok(number),
        None => deserialize(tag),
    }
}

fn deserialize_number(tag: &Nbt) -> Option<Json> {
    Some(match tag {
        Nbt::Byte(value) => Json::from(*value),
        Nbt::Short(value) => Json::from(*value),
        Nbt::Int(value) => Json::from(*value),
        Nbt::Long(value) => Json::from(*value),
        Nbt::Float(value) => Json::from(*value),
        Nbt::Double(value) => Json::from(*value),
        _ => return None,
    })
}

fn deserialize_profile(tag: &Nbt) -> Result<Json> {
    count_object(1)?;
    let map = match tag {
        Nbt::String(name) => return Ok(serde_json::json!({ "name": player_name(name)? })),
        Nbt::Compound(map) => map,
        _ => return Err(invalid("resolvable profile", tag)),
    };
    let mut profile = Object::new();
    if let Some(name) = get_string(map, "name") {
        profile.insert("name".to_string(), player_name(name)?.into());
    }
    if let Some(Nbt::IntArray(id)) = map.get("id") {
        profile.insert("id".to_string(), deserialize_uuid(id)?.to_string().into());
    }
    if let Some(texture) = get_string(map, "texture") {
        profile.insert("texture".to_string(), key(texture)?.into());
    }
    if let Some(Nbt::List(properties)) = map.get("properties") {
        count_values(properties.len())?;
        count_object(properties.len().saturating_mul(11))?;
        let properties = properties.iter().filter_map(|property| {
            let Nbt::Compound(property) = property else { return None };
            let mut json = Object::new();
            for field in ["name", "value"] {
                json.insert(field.to_string(), get_string(property, field).unwrap_or_default().into());
            }
            if let Some(signature) = get_string(property, "signature") {
                json.insert("signature".to_string(), signature.into());
            }
            Some(Json::Object(json))
        });
        profile.insert("properties".to_string(), properties.collect());
    }
    Ok(profile.into())
}

/// Ported from: `PlayerHeadObjectContents.isValidName` of adventure, which refuses `~`, although its `NAME_REGEX`
/// has it
fn player_name(name: &str) -> Result<&str> {
    if name.len() > 16 || name.bytes().any(|c| c <= 32 || c >= 126) {
        return Err(error(format!("Invalid player name: {name}")));
    }
    Ok(name)
}

fn deserialize_color(color: &str) -> Result<Cow<'_, str>> {
    let hex = color.strip_prefix('#').and_then(|hex| i32::from_str_radix(hex, 16).ok());
    match hex {
        Some(rgb) => Ok(format!("#{:06X}", rgb & 0xFF_FFFF).into()),
        None if NAMED_COLORS.contains(&color) => Ok(color.into()),
        None => Err(error(format!("Unknown color {color}"))),
    }
}

fn deserialize_style(map: &Compound, style: &mut Object) -> Result<()> {
    let mut put = |key: &str, value: Json| style.insert(key.to_string(), value);
    if let Some(color) = get_string(map, "color") {
        put("color", deserialize_color(color)?.into());
    }
    if let Some(color) = map.get("shadow_color") {
        put("shadow_color", deserialize_argb(color)?.into());
    }
    put_decorations(map, style);
    let mut put = |key: &str, value: Json| style.insert(key.to_string(), value);
    if let Some(Nbt::Compound(event)) = map.get("click_event") {
        put("click_event", deserialize_click_event(event)?);
    }
    if let Some(insertion) = get_string(map, "insertion") {
        put("insertion", insertion.into());
    }
    if let Some(font) = get_string(map, "font") {
        put("font", key(font)?.into());
    }
    Ok(())
}

fn put_decorations(map: &Compound, style: &mut Object) {
    for decoration in DECORATIONS {
        if let Some(value) = get_bool(map, decoration) {
            put(style, decoration, value.into());
        }
    }
}

/// The name of the field that says what a click does
fn click_event_field(action: &str) -> Option<&'static str> {
    Some(match action {
        "open_url" => "url",
        "open_file" => "path",
        "run_command" | "suggest_command" => "command",
        "change_page" => "page",
        "copy_to_clipboard" => "value",
        "show_dialog" => "dialog",
        "custom" => "id",
        _ => return None,
    })
}

/// What a click does. Adventure looks at links and pages when it makes the event.
///
/// Ported from: `ClickEvent.Action.OpenUrl.validate` and `ClickEvent.Action.ChangePage.validate` of adventure
fn deserialize_click_event(map: &Compound) -> Result<Json> {
    count_object(1)?;
    let action = get_string(map, "action").unwrap_or_default();
    let field = click_event_field(action).ok_or_else(|| error(format!("Unknown click event action {action:?}")))?;
    let value = match (action, map.get(field)) {
        ("open_url", _) => {
            let url = get_string(map, field).unwrap_or_default();
            if !is_link(url) {
                return Err(error(format!("Syntax exception in payload value: {url}")));
            }
            url.into()
        }
        ("change_page", page) => {
            // One that is missing or no number is 0
            let page = if let Some(Nbt::Int(page)) = page { *page } else { 0 };
            if page < 1 {
                return Err(error(format!(
                    "Change page payload integer must be greater than or equal to 1, was {page}"
                )));
            }
            page.into()
        }
        ("show_dialog", Some(Nbt::String(reference))) => key(reference)?.into(),
        ("show_dialog", Some(inline @ Nbt::Compound(_))) => to_json(inline)?,
        ("show_dialog", dialog) => {
            let found = dialog.map_or("nothing", nbt_type_name);
            return Err(error(format!("Expected a string reference or compound tag, got {found}")));
        }
        // Java does not decode the payload either
        ("custom", _) => key(get_string(map, field).unwrap_or_default())?.into(),
        _ => get_string(map, field).unwrap_or_default().into(),
    };
    Ok(serde_json::json!({ "action": action, field: value }))
}

/// Belongs to the style, but has another component inside of it
fn deserialize_hover_event(map: &Compound, style: &mut Object) -> Result<()> {
    let Some(Nbt::Compound(event)) = map.get("hover_event") else { return Ok(()) };
    let (mut event, inner) = deserialize_hover_content(event)?;
    if let Some((field, tag)) = inner {
        put(&mut event, field, deserialize(tag)?);
    }
    put(style, "hover_event", event.into());
    Ok(())
}

/// What the event shows, without the component inside of it
fn deserialize_hover_content(map: &Compound) -> Result<(Object, Inner<'_>)> {
    count_object(1)?;
    let action = get_string(map, "action").unwrap_or_default();
    let mut event = Object::from_iter([("action".to_string(), action.into())]);
    let mut inner = None;
    let mut put = |key: &str, value: Json| event.insert(key.to_string(), value);
    match action {
        "show_text" => {
            let value = map.get("value").ok_or_else(|| error("Hover event without text".into()))?;
            inner = Some(("value", value));
        }
        "show_item" => {
            put("id", key(get_string(map, "id").unwrap_or_default())?.into());
            if let Some(Nbt::Int(count)) = map.get("count") {
                put("count", (*count).into());
            }
            if let Some(Nbt::Compound(components)) = map.get("components") {
                count_object(components.len())?;
                let components = components.iter().map(|(name, value)| {
                    let removed = name.strip_prefix('!');
                    let name = key(removed.unwrap_or(name))?;
                    Ok(match removed {
                        Some(_) => (format!("!{name}"), Json::Object(Object::new())),
                        None => (name, to_json(value)?),
                    })
                });
                put("components", Json::Object(components.collect::<Result<_>>()?));
            }
        }
        "show_entity" => {
            put("id", key(get_string(map, "id").unwrap_or_default())?.into());
            let uuid = match map.get("uuid") {
                Some(Nbt::IntArray(id)) => deserialize_uuid(id)?,
                Some(Nbt::String(id)) => Uuid::parse_str(id).map_err(|e| error(format!("Invalid UUID {id}: {e}")))?,
                id => {
                    let found = id.map_or("nothing", nbt_type_name);
                    return Err(error(format!("Don't know how to leniently parse UUID: {found}")));
                }
            };
            put("uuid", uuid.to_string().into());
            inner = map.get("name").map(|name| ("name", name));
        }
        _ => return Err(error(format!("Don't know how to parse hover event action: {action:?}"))),
    }
    Ok((event, inner))
}

fn deserialize_argb(tag: &Nbt) -> Result<i32> {
    match tag {
        // Alpha comes last in the list, but first in the number
        Nbt::List(list) => {
            let floats = list.iter().map(|value| match value {
                Nbt::Float(value) => Some((value * 255.0).floor() as i32 & 0xFF),
                _ => None,
            });
            let Some([red, green, blue, alpha]) =
                floats.collect::<Option<Vec<_>>>().and_then(|floats| <[i32; 4]>::try_from(floats).ok())
            else {
                return Err(error(format!("ARGB vector must contain exactly 4 floats, got {}", list.len())));
            };
            Ok(alpha << 24 | red << 16 | green << 8 | blue)
        }
        Nbt::Byte(value) => Ok((*value).into()),
        Nbt::Short(value) => Ok((*value).into()),
        Nbt::Int(value) => Ok(*value),
        Nbt::Long(value) => Ok(*value as i32),
        Nbt::Float(value) => Ok(*value as i32),
        Nbt::Double(value) => Ok(*value as i32),
        _ => Err(invalid("ARGB colour", tag)),
    }
}

fn get_list<'a>(map: &'a Compound, key: &str) -> impl Iterator<Item = &'a Nbt> {
    let list = match map.get(key) {
        Some(Nbt::List(list)) => list.as_slice(),
        _ => &[],
    };
    list.iter().map(NbtComponentSerializer::unwrap_list_element)
}

/// Makes a list whose elements all have the same type
///
/// Ported from: `HeterogeneousNbtList.build`
fn heterogeneous_list(tags: Vec<Nbt>) -> Nbt {
    let same_type = tags.windows(2).all(|pair| std::mem::discriminant(&pair[0]) == std::mem::discriminant(&pair[1]));
    if same_type && !matches!(tags.first(), Some(Nbt::Compound(_))) {
        return Nbt::List(tags);
    }
    let wrap = |tag| match tag {
        Nbt::Compound(map) if !(map.len() == 1 && map.contains_key("")) => Nbt::Compound(map),
        tag => Nbt::Compound(HashMap::from([(String::new(), tag)])),
    };
    Nbt::List(tags.into_iter().map(wrap).collect())
}

fn get_string<'a>(map: &'a Compound, key: &str) -> Option<&'a str> {
    match map.get(key) {
        Some(Nbt::String(value)) => Some(value),
        _ => None,
    }
}

fn get_bool(map: &Compound, key: &str) -> Option<bool> {
    match map.get(key) {
        Some(Nbt::Byte(value)) => Some(*value != 0),
        _ => None,
    }
}

/// Adds the default namespace to a key, and refuses characters that no key can have
///
/// Ported from: `Key.key` of adventure
pub(crate) fn key(key: &str) -> Result<String> {
    let (namespace, value) = key.split_once(':').unwrap_or(("minecraft", key));
    let namespace = if namespace.is_empty() { "minecraft" } else { namespace };
    let allowed = |c: char| matches!(c, 'a'..='z' | '0'..='9' | '_' | '-' | '.');
    if !namespace.chars().all(allowed) || !value.chars().all(|c| allowed(c) || c == '/') {
        return Err(error(format!("Invalid key {key:?}")));
    }
    Ok(format!("{namespace}:{value}"))
}

fn deserialize_uuid(array: &[i32]) -> Result<Uuid> {
    let [a, b, c, d] = array else {
        return Err(error(format!("UUID int array must have exactly 4 ints, got {}", array.len())));
    };
    let join = |high: &i32, low: &i32| u64::from(*high as u32) << 32 | u64::from(*low as u32);
    Ok(Uuid::from_u64_pair(join(a, b), join(c, d)))
}

fn serialize_uuid(uuid: Uuid) -> Nbt {
    let bits = uuid.as_u128();
    Nbt::IntArray([96, 64, 32, 0].iter().map(|shift| (bits >> shift) as i32).collect())
}

/// Dialogs and data components are only passed on
fn to_json(tag: &Nbt) -> Result<Json> {
    Ok(match tag {
        Nbt::Compound(map) => {
            count_object(map.len())?;
            let fields = map.iter().map(|(key, value)| Ok((key.clone(), to_json(value)?)));
            Json::Object(fields.collect::<Result<_>>()?)
        }
        Nbt::List(list) => {
            count_values(list.len())?;
            let values = list.iter().map(|tag| to_json(NbtComponentSerializer::unwrap_list_element(tag)));
            Json::Array(values.collect::<Result<_>>()?)
        }
        Nbt::EmptyList(_) => Json::Array(Vec::new()),
        Nbt::String(value) => value.clone().into(),
        Nbt::Byte(value) => (*value).into(),
        Nbt::Short(value) => (*value).into(),
        Nbt::Int(value) => (*value).into(),
        Nbt::Long(value) => (*value).into(),
        Nbt::Float(value) => (*value).into(),
        Nbt::Double(value) => (*value).into(),
        Nbt::ByteArray(array) => numbers(array)?,
        Nbt::IntArray(array) => numbers(array)?,
        Nbt::LongArray(array) => numbers(array)?,
    })
}

fn numbers<T: Copy + Into<Json>>(array: &[T]) -> Result<Json> {
    count_values(array.len())?;
    Ok(array.iter().copied().map(Into::into).collect())
}

fn to_nbt(json: &Json) -> Nbt {
    match json {
        Json::Object(object) => Nbt::Compound(object.iter().map(|(key, value)| (key.clone(), to_nbt(value))).collect()),
        Json::Array(array) => heterogeneous_list(array.iter().map(to_nbt).collect()),
        Json::String(value) => Nbt::String(value.clone()),
        Json::Bool(value) => Nbt::Byte((*value).into()),
        Json::Number(number) => match number.as_i64() {
            Some(value) => i32::try_from(value).map_or(Nbt::Long(value), Nbt::Int),
            None => Nbt::Double(number.as_f64().unwrap_or_default()),
        },
        Json::Null => Nbt::String(String::new()),
    }
}

fn serialize(json: &Json) -> Nbt {
    match json {
        Json::Object(component) => {
            // Text without a style or children is just the text
            if let (1, Some(Json::String(text))) = (component.len(), component.get("text")) {
                return Nbt::String(text.clone());
            }
            let fields = component.iter().filter(|(_, value)| !value.is_null());
            Nbt::Compound(fields.map(|(key, value)| (key.clone(), serialize_field(key, value))).collect())
        }
        // A list is its first component, which has the others as children
        Json::Array(list) => match list.split_first() {
            Some((first, children)) => serialize_list_component(first, children),
            None => Nbt::String(String::new()),
        },
        Json::String(text) => Nbt::String(text.clone()),
        Json::Null => Nbt::String(String::new()),
        primitive => Nbt::String(primitive.to_string()),
    }
}

fn serialize_list_component(first: &Json, children: &[Json]) -> Nbt {
    let first = match first {
        // The component may be a list itself
        Json::Array(list) => match list.split_first() {
            Some((first, inner)) => append(first.clone(), inner.to_vec()),
            None => Json::String(String::new()),
        },
        first => first.clone(),
    };
    serialize(&append(first, children.to_vec()))
}

fn serialize_field(key: &str, value: &Json) -> Nbt {
    match (key, value) {
        ("extra", Json::Array(list)) => heterogeneous_list(list.iter().map(serialize).collect()),
        ("with", Json::Array(list)) => {
            let arguments = list.iter().map(|argument| match argument {
                Json::Number(_) | Json::Bool(_) => to_nbt(argument),
                component => serialize(component),
            });
            heterogeneous_list(arguments.collect())
        }
        ("separator" | "fallback", value) => serialize(value),
        ("hover_event", Json::Object(event)) => {
            let fields = event.iter().map(|(key, value)| {
                let value = match (key.as_str(), value) {
                    ("value" | "name", component) => serialize(component),
                    ("uuid", Json::String(id)) => Uuid::parse_str(id).map_or_else(|_| to_nbt(value), serialize_uuid),
                    _ => to_nbt(value),
                };
                (key.clone(), value)
            });
            Nbt::Compound(fields.collect())
        }
        ("player", Json::Object(profile)) => {
            let fields = profile.iter().map(|(key, value)| {
                let id = value.as_str().filter(|_| key == "id").and_then(|id| Uuid::parse_str(id).ok());
                (key.clone(), id.map_or_else(|| to_nbt(value), serialize_uuid))
            });
            Nbt::Compound(fields.collect())
        }
        _ => to_nbt(value),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Both ways give the same for any component, and only simple ones take the short one
    #[test]
    fn the_short_way_of_simple_texts_changes_nothing() {
        // Always the same, but not regular
        struct Random(u32);
        impl Random {
            fn below(&mut self, limit: u32) -> u32 {
                self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (self.0 >> 12) % limit
            }

            fn component(&mut self, depth: u32) -> Nbt {
                let texts = ["", "Coins: ", "§aKills §f12", "\"quoted\" \\ \n\t\u{1}", "ä 日本 \u{1F600}", "a"];
                let text = Nbt::String(texts[self.below(texts.len() as u32) as usize].into());
                if self.below(5) == 0 {
                    return text;
                }
                let mut map = Compound::from([("text".to_string(), text)]);
                let colors =
                    ["red", "gold", "#ffaa00", "#FFF", "#-1", "minecraft:red", "nothing", "white", "gray", "aqua"];
                if self.below(2) == 0 {
                    map.insert("color".into(), Nbt::String(colors[self.below(colors.len() as u32) as usize].into()));
                }
                for decoration in DECORATIONS {
                    if self.below(6) == 0 {
                        map.insert(decoration.into(), Nbt::Byte(self.below(3) as i8));
                    }
                }
                if depth > 0 && self.below(2) == 0 {
                    let children = (0..self.below(4)).map(|_| match self.below(4) {
                        0 => Nbt::Compound(Compound::from([(String::new(), self.component(depth - 1))])),
                        _ => self.component(depth - 1),
                    });
                    map.insert("extra".into(), Nbt::List(children.collect()));
                }
                // What the short way leaves to the other one, or what isn't valid
                match self.below(40) {
                    0 => _ = map.insert("insertion".into(), Nbt::String("a".into())),
                    1 => _ = map.insert("unknown".into(), Nbt::Int(1)),
                    2 => _ = map.insert("bold".into(), Nbt::String("no".into())),
                    3 => _ = map.insert("text".into(), Nbt::Int(5)),
                    4 => _ = map.insert("extra".into(), Nbt::Int(5)),
                    5 => _ = map.insert("color".into(), Nbt::Int(5)),
                    6 => _ = map.insert("translate".into(), Nbt::String("a.b".into())),
                    7 => {
                        let show = [("action", Nbt::String("show_text".into())), ("value", Nbt::String("b".into()))];
                        let show = show.map(|(key, value)| (key.to_string(), value));
                        map.insert("hover_event".into(), Nbt::Compound(show.into()));
                    }
                    _ => {}
                }
                Nbt::Compound(map)
            }
        }
        let mut random = Random(1);
        let (mut simple, mut others, mut errors) = (0, 0, 0);
        for _ in 0..20_000 {
            let component = random.component(3);
            let mut json = Vec::new();
            let is_simple = write_simple(&component, &mut json);
            match deserialize(&component) {
                Ok(expected) if is_simple => {
                    let json: Json = serde_json::from_slice(&json).unwrap();
                    assert_eq!(json, expected, "{component:?}");
                    simple += 1;
                }
                Ok(_) => others += 1,
                Err(_) => {
                    assert!(!is_simple, "{component:?}");
                    errors += 1;
                }
            }
        }
        assert!(simple > 5000 && others > 500 && errors > 500, "{simple} {others} {errors}");
    }

    fn compound<const N: usize>(entries: [(&str, Nbt); N]) -> Nbt {
        Nbt::Compound(entries.into_iter().map(|(key, value)| (key.to_string(), value)).collect())
    }

    fn string(value: &str) -> Nbt {
        Nbt::String(value.to_string())
    }

    fn list<const N: usize>(tags: [Nbt; N]) -> Nbt {
        heterogeneous_list(tags.to_vec())
    }

    fn read(tag: &Nbt) -> Option<Json> {
        deserialize(tag).ok()
    }

    /// Both directions, like the tests of the Java library
    fn check(tag: Nbt, json: Json) {
        assert_eq!(read(&tag), Some(json.clone()), "{tag:?}");
        assert_eq!(serialize(&json), tag, "{json}");
    }

    /// The threads that handle packets have 2 MiB. Half of it leaves enough for everything else.
    #[test]
    fn the_deepest_text_needs_little_of_the_stack() {
        const LEVELS: usize = 513;
        // How many levels of NBT each kind takes, and a component around another one
        type Around = fn(Nbt) -> Nbt;
        let kinds: [(usize, Around); 6] = [
            (1, |inner| compound([("selector", string("@a")), ("separator", inner)])),
            (1, |inner| compound([("sprite", string("a:b")), ("fallback", inner)])),
            (2, |inner| compound([("translate", string("a")), ("with", Nbt::List(vec![inner]))])),
            (2, |inner| compound([("text", string("a")), ("extra", Nbt::List(vec![inner]))])),
            (1, |inner| Nbt::List(vec![inner])),
            (2, |inner| {
                let event = compound([("action", string("show_text")), ("value", inner)]);
                compound([("text", string("a")), ("hover_event", event)])
            }),
        ];
        for (levels, around) in kinds {
            let tag = (0..(LEVELS - 1) / levels).fold(string("a"), |inner, _| around(inner));
            let reader = std::thread::Builder::new().stack_size(1024 * 1024);
            let reader = reader.spawn(move || deserialize(&tag).map(|json| (json, tag)));
            assert!(reader.unwrap().join().unwrap().is_ok());
        }
    }

    /// Cases of `NbtComponentSerializerTest`
    #[test]
    fn contents_are_converted_like_in_java() {
        check(string("hiiiiiiiiiiiiii I luv cats"), json!("hiiiiiiiiiiiiii I luv cats"));
        let argument = compound([("text", string("argument 2")), ("color", string("gray"))]);
        check(
            compound([
                ("translate", string("message.about.cats")),
                ("fallback", string("another.message")),
                ("with", list([string("argument 1"), argument])),
            ]),
            json!({
                "translate": "message.about.cats",
                "fallback": "another.message",
                "with": ["argument 1", {"text": "argument 2", "color": "gray"}],
            }),
        );
        check(
            compound([("keybind", string("key.left")), ("italic", Nbt::Byte(0))]),
            json!({"keybind": "key.left", "italic": false}),
        );
        let score = [("name", string("eclipseisoffline")), ("objective", string("diamonds_mined"))];
        check(
            compound([("score", compound(score))]),
            json!({"score": {"name": "eclipseisoffline", "objective": "diamonds_mined"}}),
        );
        check(compound([("selector", string("@a"))]), json!({"selector": "@a"}));
        check(
            compound([("selector", string("@a[tag=cool]")), ("separator", string(".-."))]),
            json!({"selector": "@a[tag=cool]", "separator": ".-."}),
        );
        check(
            compound([("nbt", string("SelectedItem.id")), ("entity", string("@s"))]),
            json!({"nbt": "SelectedItem.id", "entity": "@s"}),
        );
        check(
            compound([
                ("nbt", string("my_custom.storage_key")),
                ("interpret", Nbt::Byte(1)),
                ("storage", string("geyser:custom_storage")),
            ]),
            json!({
                "nbt": "my_custom.storage_key", "interpret": true, "storage": "geyser:custom_storage",
            }),
        );
        check(
            compound([("nbt", string("Items[3]")), ("separator", string(".")), ("block", string("1 2 3"))]),
            json!({"nbt": "Items[3]", "separator": ".", "block": "1 2 3"}),
        );
        check(
            compound([
                ("atlas", string("minecraft:item")),
                ("sprite", string("geyser:diamond")),
                ("fallback", string("an alt text")),
            ]),
            json!({"atlas": "minecraft:item", "sprite": "geyser:diamond", "fallback": "an alt text"}),
        );
        let id = Nbt::IntArray(vec![568551383, 634342971, -1301730230, 805981675]);
        check(
            compound([
                ("player", compound([("id", id)])),
                ("hat", Nbt::Byte(0)),
                ("fallback", compound([("keybind", string("key.forward")), ("strikethrough", Nbt::Byte(1))])),
            ]),
            json!({
                "player": {"id": "21e367d7-25cf-4e3b-b269-2c4a300a4deb"},
                "hat": false,
                "fallback": {"keybind": "key.forward", "strikethrough": true},
            }),
        );
        assert_eq!(read(&compound([("player", string("Redned"))])), Some(json!({"player": {"name": "Redned"}})));
    }

    #[test]
    fn arguments_may_be_numbers() {
        for number in [Nbt::Double(5.2), Nbt::Int(-100), Nbt::Long(1 << 40)] {
            let argument = deserialize_argument(&number).unwrap();
            assert_eq!(serialize_field("with", &json!([argument])), Nbt::List(vec![number]));
        }
        assert_eq!(deserialize_argument(&Nbt::Short(345)).unwrap(), json!(345));
        let nested = compound([("text", string("hello")), ("extra", list([string("2"), string("4")]))]);
        assert_eq!(deserialize_argument(&nested).unwrap(), json!({"text": "hello", "extra": ["2", "4"]}));
    }

    /// Cases of `NbtComponentSerializerTest.LIST_COMPONENTS`
    #[test]
    fn the_first_component_of_a_list_has_the_others_as_children() {
        assert_eq!(
            read(&list([string("test"), string("5"), string("4")])),
            Some(json!({"text": "test", "extra": ["5", "4"]}))
        );
        assert_eq!(
            read(&list([string("test"), list([string("5"), string("4")])])),
            Some(json!({"text": "test", "extra": [{"text": "5", "extra": ["4"]}]}))
        );
        let first =
            compound([("translate", string("hello.world")), ("color", string("#BBEEBB")), ("bold", Nbt::Byte(0))]);
        let done = compound([("text", string("done!")), ("bold", Nbt::Byte(1))]);
        assert_eq!(
            read(&list([first, list([string("123"), done])])),
            Some(json!({
                "translate": "hello.world", "color": "#BBEEBB", "bold": false,
                "extra": [{"text": "123", "extra": [{"text": "done!", "bold": true}]}],
            }))
        );
        assert_eq!(read(&Nbt::List(vec![])), None);
        // The same for JSON that is written
        assert_eq!(
            serialize(&json!(["a", {"text": "b", "bold": true}])),
            compound([
                ("text", string("a")),
                ("extra", list([compound([("text", string("b")), ("bold", Nbt::Byte(1))])])),
            ])
        );
    }

    #[test]
    fn invalid_components_are_refused() {
        for tag in [
            Nbt::Int(5),
            compound([]),
            compound([("nbt", string("path_without_source"))]),
            compound([("text", string("a")), ("color", string("no_color"))]),
            compound([("text", string("a")), ("font", string("Upper Case"))]),
            compound([("player", Nbt::Int(1234))]),
            compound([("player", compound([("id", Nbt::IntArray(vec![]))]))]),
        ] {
            assert_eq!(read(&tag), None, "{tag:?}");
        }
    }

    fn text_with(event: Nbt) -> Nbt {
        compound([("text", string("a")), ("click_event", event)])
    }

    /// Asked from the classes of the Java Geyser of the pin, as are the answers of the next tests
    #[test]
    fn an_nbt_text_is_not_both_plain_and_interpreted() {
        for source in [("entity", "@s"), ("block", "1 2 3"), ("storage", "a:b")] {
            let text = |interpret, plain| {
                compound([
                    ("nbt", string("a")),
                    ("interpret", Nbt::Byte(interpret)),
                    ("plain", Nbt::Byte(plain)),
                    (source.0, string(source.1)),
                ])
            };
            let json = |flag: &str| Some(json!({"nbt": "a", flag: true, source.0: source.1}));
            assert_eq!(read(&text(1, 0)), json("interpret"));
            assert_eq!(read(&text(0, 1)), json("plain"));
            assert!(read(&text(0, 0)).is_some());
            assert_eq!(read(&text(1, 1)), None);
        }
    }

    #[test]
    fn a_link_has_to_be_an_address() {
        let link = |url: Nbt| read(&text_with(compound([("action", string("open_url")), ("url", url)])));
        for url in ["https://example.com/?a=b#c", "example.com", ""] {
            assert_eq!(link(string(url)).unwrap()["click_event"], json!({"action": "open_url", "url": url}));
        }
        // No text at all is an empty one
        assert_eq!(link(Nbt::Int(1)).unwrap()["click_event"]["url"], json!(""));
        for url in ["https://example.com/a b", "https://", "100%"] {
            assert_eq!(link(string(url)), None, "{url}");
        }
        // Only links are looked at
        let copy = compound([("action", string("copy_to_clipboard")), ("value", string("a b"))]);
        assert!(read(&text_with(copy)).is_some());
    }

    #[test]
    fn pages_begin_at_one() {
        let page = |page: Nbt| read(&text_with(compound([("action", string("change_page")), ("page", page)])));
        assert_eq!(page(Nbt::Int(1)).unwrap()["click_event"], json!({"action": "change_page", "page": 1}));
        for wrong in [Nbt::Int(0), Nbt::Int(-1), Nbt::Int(i32::MIN), string("1"), Nbt::Byte(1)] {
            assert_eq!(page(wrong.clone()), None, "{wrong:?}");
        }
        assert_eq!(read(&text_with(compound([("action", string("change_page"))]))), None);
    }

    #[test]
    fn a_player_head_needs_a_possible_name() {
        for name in ["", "Notch", "!\"}", "1234567890123456"] {
            for player in [string(name), compound([("name", string(name))])] {
                assert_eq!(read(&compound([("player", player)])), Some(json!({"player": {"name": name}})));
            }
        }
        for name in ["12345678901234567", "a b", "a~", "a\u{7F}", "ä", "\n"] {
            for player in [string(name), compound([("name", string(name))])] {
                assert_eq!(read(&compound([("player", player)])), None, "{name}");
            }
        }
    }

    #[test]
    fn a_wrong_part_anywhere_in_a_text_makes_all_of_it_wrong() {
        let wrong = || text_with(compound([("action", string("change_page")), ("page", Nbt::Int(0))]));
        let hover = compound([("action", string("show_text")), ("value", wrong())]);
        for text in [
            compound([("text", string("a")), ("extra", Nbt::List(vec![wrong()]))]),
            compound([("translate", string("a")), ("with", Nbt::List(vec![wrong()]))]),
            compound([("selector", string("@a")), ("separator", wrong())]),
            compound([("sprite", string("a:b")), ("fallback", wrong())]),
            compound([("text", string("a")), ("hover_event", hover)]),
            Nbt::List(vec![compound([("text", string("a"))]), wrong()]),
        ] {
            assert_eq!(read(&text), None, "{text:?}");
        }
    }

    /// Unlike the style of a text, nothing in it is wrong
    #[test]
    fn a_style_alone_only_has_a_color_and_decorations() {
        let wrong = compound([("action", string("change_page")), ("page", Nbt::Int(0))]);
        let style = |color: &str| {
            NbtComponentSerializer::tag_style_to_json(&compound([
                ("color", string(color)),
                ("bold", Nbt::Byte(1)),
                ("click_event", wrong.clone()),
                ("font", string("Upper Case")),
                ("insertion", string("a")),
                ("shadow_color", Nbt::Int(1)),
            ]))
        };
        assert_eq!(Json::Object(style("red")), json!({"color": "red", "bold": true}));
        assert_eq!(Json::Object(style("#ABCDEF")), json!({"color": "#ABCDEF", "bold": true}));
        for color in ["", "no_color", "#", "#no"] {
            assert_eq!(Json::Object(style(color)), json!({"bold": true}), "{color}");
        }
        assert!(NbtComponentSerializer::tag_style_to_json(&Nbt::Int(1)).is_empty());
    }

    /// Cases of `StyleSerializerTest`
    #[test]
    fn styles_are_converted_like_in_java() {
        for (tag, json) in [
            (vec![("color", string("dark_purple"))], json!({"color": "dark_purple"})),
            (vec![("color", string("#AACCEE"))], json!({"color": "#AACCEE"})),
            (vec![("shadow_color", Nbt::Int(0xAABB_CCDD_u32 as i32))], json!({"shadow_color": 0xAABB_CCDD_u32 as i32})),
            (
                vec![
                    ("bold", Nbt::Byte(1)),
                    ("italic", Nbt::Byte(0)),
                    ("underlined", Nbt::Byte(0)),
                    ("strikethrough", Nbt::Byte(0)),
                    ("obfuscated", Nbt::Byte(1)),
                    ("insertion", string("h")),
                    ("font", string("geyser:my_super_cool_font")),
                ],
                json!({
                    "bold": true, "italic": false, "underlined": false, "strikethrough": false,
                    "obfuscated": true, "insertion": "h", "font": "geyser:my_super_cool_font",
                }),
            ),
        ] {
            let map: Compound = tag.into_iter().map(|(key, tag)| (key.to_string(), tag)).collect();
            let tag = Nbt::Compound(map);
            let mut style = Object::new();
            let Nbt::Compound(map) = &tag else { unreachable!() };
            deserialize_style(map, &mut style).unwrap();
            assert_eq!(Json::Object(style), json);
            assert_eq!(serialize(&json), tag);
        }
    }

    /// Cases of `ClickEventSerializerTest`
    #[test]
    fn click_events_are_converted_like_in_java() {
        for (action, field, value, json) in [
            ("open_url", "url", string("https://a.b"), json!("https://a.b")),
            ("open_file", "path", string("/home"), json!("/home")),
            ("run_command", "command", string("give @s stone"), json!("give @s stone")),
            ("suggest_command", "command", string("clear"), json!("clear")),
            ("change_page", "page", Nbt::Int(5), json!(5)),
            ("copy_to_clipboard", "value", string("aGVs"), json!("aGVs")),
            ("show_dialog", "dialog", string("geyser:login_form"), json!("geyser:login_form")),
            ("show_dialog", "dialog", compound([]), json!({})),
            ("custom", "id", string("geyser:my_payload"), json!("geyser:my_payload")),
        ] {
            let event = compound([("action", string(action)), (field, value)]);
            let json = json!({"text": "a", "click_event": {"action": action, field: json}});
            check(compound([("text", string("a")), ("click_event", event)]), json);
        }
        for event in [
            compound([("action", string("show_dialog")), ("dialog", Nbt::Int(12345))]),
            compound([("action", string("fly"))]),
        ] {
            assert_eq!(read(&compound([("text", string("a")), ("click_event", event)])), None);
        }
    }

    /// Cases of `HoverEventSerializerTest`
    #[test]
    fn hover_events_are_converted_like_in_java() {
        let uuid = Nbt::IntArray(vec![-1672631430, -75086590, -1822946037, 1701451835]);
        for (event, json) in [
            (
                compound([("action", string("show_text")), ("value", string("test 1 2 3"))]),
                json!({"action": "show_text", "value": "test 1 2 3"}),
            ),
            (
                compound([
                    ("action", string("show_item")),
                    ("id", string("minecraft:diamond_sword")),
                    ("count", Nbt::Int(32)),
                    (
                        "components",
                        compound([("minecraft:damage", Nbt::Int(50)), ("!minecraft:item_name", compound([]))]),
                    ),
                ]),
                json!({
                    "action": "show_item", "id": "minecraft:diamond_sword", "count": 32,
                    "components": {"minecraft:damage": 50, "!minecraft:item_name": {}},
                }),
            ),
            (
                compound([
                    ("action", string("show_entity")),
                    ("name", string("eclipseisoffline")),
                    ("id", string("minecraft:zombie")),
                    ("uuid", uuid),
                ]),
                json!({
                    "action": "show_entity", "name": "eclipseisoffline", "id": "minecraft:zombie",
                    "uuid": "9c4dab7a-fb86-4502-9358-0d0b656a183b",
                }),
            ),
        ] {
            let json = json!({"text": "a", "hover_event": json});
            check(compound([("text", string("a")), ("hover_event", event)]), json);
        }
        let achievement = compound([("action", string("show_achievement"))]);
        assert_eq!(read(&compound([("text", string("a")), ("hover_event", achievement)])), None);
    }

    /// Cases of `NbtUtilTest`
    #[test]
    fn shadow_colors_may_be_a_vector() {
        let floats = |floats: &[f32]| Nbt::List(floats.iter().map(|value| Nbt::Float(*value)).collect());
        // Red, green, blue and alpha
        assert_eq!(deserialize_argb(&floats(&[0.2, 0.4, 0.6, 0.8])).unwrap(), 0xCC33_6699_u32 as i32);
        assert_eq!(deserialize_argb(&Nbt::Int(0x2132_5678)).unwrap(), 0x2132_5678);
        assert!(deserialize_argb(&floats(&[])).is_err());
        assert!(deserialize_argb(&floats(&[0.2, 0.4])).is_err());
        assert!(deserialize_argb(&Nbt::List(vec![Nbt::Double(0.2); 4])).is_err());
        assert!(deserialize_argb(&string("0")).is_err());
    }

    #[test]
    fn components_nest_as_deep_as_in_nbt() {
        let nest = |count: usize| format!(r#"{}"a"{}"#, r#"{"extra":["#.repeat(count), r#"],"text":""}"#.repeat(count));
        std::thread::Builder::new()
            .stack_size(2 << 20)
            .spawn(move || {
                for count in [1, 64, 256] {
                    let tag = NbtComponentSerializer::json_component_to_tag(&nest(count));
                    assert!(matches!(tag, Nbt::Compound(_)), "{count}");
                    let json = NbtComponentSerializer::tag_component_to_json(&tag).unwrap();
                    assert_eq!(
                        component_from_json::<Json>(&json).unwrap(),
                        component_from_json::<Json>(&nest(count)).unwrap()
                    );
                }
            })
            .unwrap()
            .join()
            .unwrap();
    }

    /// Cases of `HeterogeneousNbtListTest`
    #[test]
    fn elements_with_different_types_are_wrapped() {
        let map = compound([("test", Nbt::Int(5))]);
        assert_eq!(
            list([map.clone(), Nbt::Double(6.3)]),
            Nbt::List(vec![map.clone(), compound([("", Nbt::Double(6.3))])])
        );
        assert_eq!(list([map.clone(), map.clone()]), Nbt::List(vec![map.clone(), map]));
        assert_eq!(list([Nbt::Int(1), Nbt::Int(2)]), Nbt::List(vec![Nbt::Int(1), Nbt::Int(2)]));
        // A compound that looks like a wrapper is wrapped too, so that it stays a compound
        let wrapper = compound([("", Nbt::Int(1))]);
        assert_eq!(list([wrapper.clone()]), Nbt::List(vec![compound([("", wrapper)])]));
    }
}
