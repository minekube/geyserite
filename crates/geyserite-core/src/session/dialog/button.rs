//! Dialog button
//!
//! Ported from: org/geysermc/geyser/session/dialog/DialogButton.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/dialog/DialogButton.java
//!
//! Represents a button in a dialog with a label and optional action.

use std::collections::HashMap;

use super::action::DialogAction;
use crate::session::GeyserSession;
use crate::translator::text::MessageTranslator;

/// A button in a dialog
#[derive(Debug, Clone)]
pub struct DialogButton {
    /// Button label text
    pub label: String,
    /// Optional action to run when clicked
    pub action: Option<DialogAction>,
}

impl DialogButton {
    /// Create a new dialog button
    pub fn new(label: String, action: Option<DialogAction>) -> Self {
        Self { label, action }
    }

    /// Read a dialog button from NBT/JSON data
    pub fn read(data: &HashMap<String, serde_json::Value>) -> Option<Self> {
        let label = data.get("label")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();

        let action = data.get("action")
            .and_then(|v| v.as_object())
            .and_then(|obj| {
                let map: HashMap<String, serde_json::Value> = obj.iter()
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect();
                DialogAction::read(&map)
            });

        Some(Self { label, action })
    }

    /// Read a list of dialog buttons from NBT/JSON data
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

    /// Read a dialog button directly from its raw network NBT tag.
    ///
    /// Ported from: `DialogButton.read(Optional<GeyserSession>, Object, Dialog.IdGetter)`.
    /// `label` is a text component (converted via [`MessageTranslator`]); `action` is a
    /// plain structural NBT compound, so it is converted to JSON generically and handed
    /// to the existing (JSON-based) [`DialogAction::read`].
    pub fn from_nbt(session: &GeyserSession, tag: &nbtx::Value) -> Option<Self> {
        let map = match tag {
            nbtx::Value::Compound(map) => map,
            _ => return None,
        };

        let label = MessageTranslator::convert_from_nullable_nbt_tag(session, map.get("label"))
            .unwrap_or_default();

        let action = map.get("action").and_then(|value| {
            let json = MessageTranslator::nbt_to_json(value)?;
            let obj = json.as_object()?;
            let action_map: HashMap<String, serde_json::Value> = obj
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            DialogAction::read(&action_map)
        });

        Some(Self { label, action })
    }

    /// Read a list of dialog buttons directly from their raw network NBT (a `TAG_List` of
    /// compounds). Ported from: `DialogButton.readList(Optional<GeyserSession>, List<NbtMap>, Dialog.IdGetter)`.
    pub fn read_list_nbt(session: &GeyserSession, list: &[nbtx::Value]) -> Vec<Self> {
        list.iter().filter_map(|tag| Self::from_nbt(session, tag)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dialog_button_creation() {
        let button = DialogButton::new("Click me".to_string(), None);
        assert_eq!(button.label, "Click me");
        assert!(button.action.is_none());
    }
}
