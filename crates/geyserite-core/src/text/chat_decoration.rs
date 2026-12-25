//! How the messages of a chat type look
//!
//! Ported from: org/geysermc/geyser/text/ChatDecoration.java

use nbtx::Value;
use serde_json::{Map, Value as Json};

use crate::registry::java::reader::Context;
use crate::translator::text::from_json;
use crate::util::nbt_map::NbtMapExt;
use geyserite_protocol_java::data::NbtComponentSerializer;

/// What is inserted into the translation
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Parameter {
    Sender,
    Target,
    Content,
}

impl Parameter {
    pub fn by_name(name: &str) -> Option<Self> {
        match name.to_lowercase().as_str() {
            "sender" => Some(Self::Sender),
            "target" => Some(Self::Target),
            "content" => Some(Self::Content),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChatDecoration {
    pub translation_key: String,
    pub parameters: Vec<Parameter>,
    /// The style of the whole message, as the JSON object of a text component
    pub style: Map<String, Json>,
}

impl ChatDecoration {
    /// Reads a chat type, which may have no decoration
    ///
    /// Note: The ID is NOT ALWAYS THE SAME! ViaVersion as of 1.19 adds two registry entries that do
    /// NOT match vanilla.
    pub fn read_chat_type(context: &Context) -> Result<Option<Self>, String> {
        let Some(chat) = context.data_as_map()?.compound("chat") else { return Ok(None) };
        let parameters = chat.list("parameters").iter().map(|parameter| match parameter {
            Value::String(parameter) => {
                Parameter::by_name(parameter).ok_or_else(|| format!("unknown parameter {parameter}"))
            }
            _ => Err("a parameter isn't a text".to_string()),
        });
        Ok(Some(Self {
            translation_key: chat.string("translation_key").to_string(),
            parameters: parameters.collect::<Result<_, _>>()?,
            style: chat.get("style").map(chat_style).unwrap_or_default(),
        }))
    }

    /// The message as a text component
    ///
    /// Ported from: `MessageTranslator.handleChatPacket`
    pub fn decorate(&self, message: &str, sender: &str, target: Option<&str>) -> String {
        use Parameter::{Content, Sender, Target};
        let json = |component: &str| {
            from_json(component).unwrap_or_else(|| component.to_string().into())
        };
        let arguments: Vec<Json> =
            [(Target, target.unwrap_or(r#""""#)), (Sender, sender), (Content, message)]
                .into_iter()
                .filter(|(parameter, _)| self.parameters.contains(parameter))
                .map(|(_, component)| json(component))
                .collect();
        let mut component = self.style.clone();
        component.insert("translate".to_string(), self.translation_key.clone().into());
        component.insert("with".to_string(), arguments.into());
        Json::Object(component).to_string()
    }
}

/// The style of a text in NBT as the JSON object of a text component
///
/// Ported from: `ChatDecoration.getStyle`
pub fn chat_style(style: &Value) -> Map<String, Json> {
    NbtComponentSerializer::tag_style_to_json(style).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::registry::java::JavaRegistryProvider;
    use crate::util::nbt_map::Compound;

    fn read(chat: Option<Vec<(&str, Value)>>) -> Result<Option<ChatDecoration>, String> {
        let compound = |entries: Vec<(&str, Value)>| {
            Value::Compound(entries.into_iter().map(|(key, value)| (key.to_string(), value)).collect())
        };
        let data = chat.map_or(Value::Compound(Compound::new()), |chat| compound(vec![("chat", compound(chat))]));
        let registries = JavaRegistryProvider::default();
        ChatDecoration::read_chat_type(&Context { registries: &registries, key: None, data: Some(&data) })
    }

    fn text(text: &str) -> Value {
        Value::String(text.to_string())
    }

    #[test]
    fn the_parameters_are_the_arguments_of_the_translation() {
        let style = Value::Compound([("color".to_string(), text("gray"))].into());
        let decoration = read(Some(vec![
            ("translation_key", text("commands.message.display.outgoing")),
            ("parameters", Value::List(vec![text("target"), text("content")])),
            ("style", style),
        ]));
        let decoration = decoration.unwrap().unwrap();
        assert_eq!(decoration.parameters, [Parameter::Target, Parameter::Content]);
        let message = decoration.decorate(r#""hi""#, r#""me""#, Some(r#""you""#));
        assert_eq!(
            serde_json::from_str::<Json>(&message).unwrap(),
            json!({
                "translate": "commands.message.display.outgoing",
                "with": ["you", "hi"],
                "color": "gray",
            })
        );
    }

    #[test]
    fn a_chat_type_may_have_no_decoration() {
        assert_eq!(read(None), Ok(None));
        assert!(read(Some(vec![("parameters", Value::List(vec![text("unknown")]))])).is_err());
    }
}
