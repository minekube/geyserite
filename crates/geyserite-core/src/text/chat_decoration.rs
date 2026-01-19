//! Chat decoration for chat type formatting
//!
//! Ported from: org/geysermc/geyser/text/ChatDecoration.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/text/ChatDecoration.java

/// Chat decoration for formatting chat messages
///
/// Implements ChatTypeDecoration with translation key, parameters, and deserialized style.
#[derive(Debug, Clone)]
pub struct ChatDecoration {
    /// The translation key for this decoration
    translation_key: String,

    /// The parameters for the translation
    parameters: Vec<ChatParameter>,

    /// The deserialized style
    deserialized_style: Style,
}

impl ChatDecoration {
    /// Creates a new chat decoration
    ///
    /// # Arguments
    /// * `translation_key` - The translation key
    /// * `parameters` - The parameters
    /// * `deserialized_style` - The deserialized style
    pub fn new(
        translation_key: String,
        parameters: Vec<ChatParameter>,
        deserialized_style: Style,
    ) -> Self {
        Self {
            translation_key,
            parameters,
            deserialized_style,
        }
    }

    /// Gets the translation key
    pub fn translation_key(&self) -> &str {
        &self.translation_key
    }

    /// Gets the parameters
    pub fn parameters(&self) -> &[ChatParameter] {
        &self.parameters
    }

    /// Gets the deserialized style
    pub fn deserialized_style(&self) -> &Style {
        &self.deserialized_style
    }

    /// Reads a chat type from registry entry context
    ///
    /// # Arguments
    /// * `context` - The registry entry context
    ///
    /// # Returns
    /// The chat type
    pub fn read_chat_type(context: &RegistryEntryContext) -> ChatType {
        // Note: The ID is NOT ALWAYS THE SAME! ViaVersion as of 1.19 adds two registry
        // entries that do NOT match vanilla.
        let tag = context.data();

        if let Some(chat) = tag.get_compound("chat") {
            let translation_key = chat.get_string("translation_key").unwrap_or_default();

            let style_tag = chat.get_compound("style");
            let style = MessageTranslator::get_style_from_nbt_map(style_tag);

            let mut parameters = Vec::new();
            if let Some(parameters_nbt) = chat.get_list("parameters") {
                for parameter in parameters_nbt {
                    if let Some(param_str) = parameter.as_string() {
                        parameters.push(ChatParameter::from_string(param_str));
                    }
                }
            }

            return ChatType::new(Some(ChatDecoration::new(
                translation_key,
                parameters,
                style,
            )));
        }

        ChatType::new(None)
    }

    /// Gets the style from a chat type decoration
    ///
    /// # Arguments
    /// * `decoration` - The decoration
    ///
    /// # Returns
    /// The style
    pub fn get_style(decoration: &dyn ChatTypeDecoration) -> Style {
        if let Some(chat_decoration) = decoration.as_any().downcast_ref::<ChatDecoration>() {
            return chat_decoration.deserialized_style().clone();
        }
        MessageTranslator::get_style_from_nbt_map(Some(decoration.style()))
    }
}

impl ChatTypeDecoration for ChatDecoration {
    fn style(&self) -> &NbtMap {
        // Should not ever be called.
        panic!("ChatDecoration::style() should not be called");
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// Chat parameter enumeration
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatParameter {
    Sender,
    Content,
    Target,
    TeamName,
}

impl ChatParameter {
    fn from_string(s: &str) -> Self {
        match s.to_uppercase().as_str() {
            "SENDER" => ChatParameter::Sender,
            "CONTENT" => ChatParameter::Content,
            "TARGET" => ChatParameter::Target,
            "TEAM_NAME" => ChatParameter::TeamName,
            _ => ChatParameter::Content,
        }
    }
}

/// Trait for chat type decoration
pub trait ChatTypeDecoration {
    fn style(&self) -> &NbtMap;
    fn as_any(&self) -> &dyn std::any::Any;
}

/// Placeholder for ChatType
pub struct ChatType {
    decoration: Option<ChatDecoration>,
}

impl ChatType {
    pub fn new(decoration: Option<ChatDecoration>) -> Self {
        Self { decoration }
    }

    /// Get the chat decoration
    pub fn decoration(&self) -> Option<&ChatDecoration> {
        self.decoration.as_ref()
    }
}

/// Placeholder for RegistryEntryContext
pub struct RegistryEntryContext;

impl RegistryEntryContext {
    pub fn data(&self) -> &NbtMap {
        todo!("Blocked on proper registry entry context from data registry system")
    }
}

/// Placeholder for NbtMap
pub struct NbtMap;

impl NbtMap {
    pub fn get_compound(&self, _key: &str) -> Option<&NbtMap> {
        None
    }

    pub fn get_string(&self, _key: &str) -> Option<String> {
        None
    }

    pub fn get_list(&self, _key: &str) -> Option<Vec<NbtValue>> {
        None
    }
}

/// Placeholder for NbtValue
pub struct NbtValue;

impl NbtValue {
    pub fn as_string(&self) -> Option<&str> {
        None
    }
}

/// Placeholder for Style
#[derive(Debug, Clone)]
pub struct Style;

/// Placeholder for MessageTranslator
pub struct MessageTranslator;

impl MessageTranslator {
    pub fn get_style_from_nbt_map(_tag: Option<&NbtMap>) -> Style {
        Style
    }
}
