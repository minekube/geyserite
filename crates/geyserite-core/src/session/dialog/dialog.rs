//! Dialog base type and implementations
//!
//! Ported from: org/geysermc/geyser/session/dialog/Dialog.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/dialog/Dialog.java
//!
//! Defines the base Dialog type and concrete dialog implementations.

use std::collections::HashMap;

use crate::session::GeyserSession;
use crate::translator::text::MessageTranslator;
use crate::util::MinecraftKey;
use super::button::DialogButton;
use super::input::{DialogInput, ParsedInputs};

/// After action behavior
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AfterAction {
    /// Close the dialog after action
    #[default]
    Close,
    /// Keep the dialog open
    None,
    /// Wait for server response
    WaitForResponse,
}

impl AfterAction {
    /// Parse from string
    pub fn from_str(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "close" => Self::Close,
            "none" => Self::None,
            "wait_for_response" => Self::WaitForResponse,
            _ => Self::Close,
        }
    }
}

/// Dialog types
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogType {
    /// Notice dialog (simple message)
    Notice,
    /// Confirmation dialog (yes/no)
    Confirmation,
    /// Multi-action dialog (multiple buttons)
    MultiAction,
    /// Server links dialog
    ServerLinks,
    /// Dialog list dialog
    DialogList,
}

impl DialogType {
    /// Get the Minecraft key for this dialog type
    pub fn key(&self) -> MinecraftKey {
        match self {
            DialogType::Notice => MinecraftKey::minecraft("notice"),
            DialogType::Confirmation => MinecraftKey::minecraft("confirmation"),
            DialogType::MultiAction => MinecraftKey::minecraft("multi_action"),
            DialogType::ServerLinks => MinecraftKey::minecraft("server_links"),
            DialogType::DialogList => MinecraftKey::minecraft("dialog_list"),
        }
    }

    /// Parse from a type string
    pub fn from_str(s: &str) -> Option<Self> {
        let key = MinecraftKey::parse(s);
        match key.path() {
            "notice" => Some(Self::Notice),
            "confirmation" => Some(Self::Confirmation),
            "multi_action" => Some(Self::MultiAction),
            "server_links" => Some(Self::ServerLinks),
            "dialog_list" => Some(Self::DialogList),
            _ => None,
        }
    }
}

/// A server-side dialog
#[derive(Debug, Clone)]
pub struct Dialog {
    /// Dialog type
    pub dialog_type: DialogType,
    /// Dialog title
    pub title: String,
    /// External title (shown in window title bar)
    pub external_title: Option<String>,
    /// Whether the dialog can be closed with ESC
    pub can_close_with_escape: bool,
    /// After action behavior
    pub after_action: AfterAction,
    /// Body text labels
    pub labels: Vec<String>,
    /// Dialog inputs
    pub inputs: Vec<DialogInput>,
    /// Default/initial inputs
    pub default_inputs: ParsedInputs,
    /// Dialog buttons
    pub buttons: Vec<DialogButton>,
    /// Cancel button (for dialogs that have one)
    pub on_cancel: Option<DialogButton>,
    /// Exit button (for dialogs that have one)
    pub exit_button: Option<DialogButton>,
}

impl Dialog {
    /// Read a dialog from NBT/JSON data
    pub fn read(data: &HashMap<String, serde_json::Value>) -> Option<Self> {
        let type_str = data.get("type")?.as_str()?;
        let dialog_type = DialogType::from_str(type_str)?;

        let title = data.get("title")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();

        let external_title = data.get("external_title")
            .and_then(|v| v.as_str())
            .map(String::from);

        let can_close_with_escape = data.get("can_close_with_escape")
            .and_then(|v| v.as_bool())
            .unwrap_or(true);

        let after_action = data.get("after_action")
            .and_then(|v| v.as_str())
            .map(AfterAction::from_str)
            .unwrap_or(AfterAction::Close);

        // Parse body
        let labels = Self::parse_body(data.get("body"));

        // Parse inputs
        let inputs = data.get("inputs")
            .and_then(|v| v.as_array())
            .map(|arr| DialogInput::read_list(arr))
            .unwrap_or_default();

        // Parse buttons
        let buttons = data.get("buttons")
            .and_then(|v| v.as_array())
            .map(|arr| DialogButton::read_list(arr))
            .unwrap_or_default();

        // Parse on_cancel
        let on_cancel = data.get("on_cancel")
            .and_then(|v| v.as_object())
            .and_then(|obj| {
                let map: HashMap<String, serde_json::Value> = obj.iter()
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect();
                DialogButton::read(&map)
            });

        // Parse exit_button
        let exit_button = data.get("exit_button")
            .and_then(|v| v.as_object())
            .and_then(|obj| {
                let map: HashMap<String, serde_json::Value> = obj.iter()
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect();
                DialogButton::read(&map)
            });

        Some(Self {
            dialog_type,
            title,
            external_title,
            can_close_with_escape,
            after_action,
            labels,
            inputs,
            default_inputs: ParsedInputs::new(),
            buttons,
            on_cancel,
            exit_button,
        })
    }

    /// Parse body content from NBT/JSON
    fn parse_body(body: Option<&serde_json::Value>) -> Vec<String> {
        match body {
            None => Vec::new(),
            Some(serde_json::Value::Object(map)) => {
                // Single body entry
                Self::parse_body_entry(map)
                    .into_iter()
                    .collect()
            }
            Some(serde_json::Value::Array(arr)) => {
                // List of body entries
                arr.iter()
                    .filter_map(|v| v.as_object())
                    .flat_map(|obj| Self::parse_body_entry(obj))
                    .collect()
            }
            Some(serde_json::Value::String(s)) => {
                // Plain string body
                vec![s.clone()]
            }
            _ => Vec::new(),
        }
    }

    /// Parse a single body entry
    fn parse_body_entry(map: &serde_json::Map<String, serde_json::Value>) -> Option<String> {
        let type_str = map.get("type")?.as_str()?;
        let key = MinecraftKey::parse(type_str);

        if key.path() == "plain_message" {
            map.get("contents")
                .and_then(|v| v.as_str())
                .map(String::from)
        } else {
            // Other types (like item display) can't be shown in forms
            None
        }
    }

    /// Read a dialog directly from its raw network NBT compound tag - the `Holder<NbtMap>`
    /// custom payload of `ClientboundShowDialogGamePacket`, or the bare compound tag of
    /// `ClientboundShowDialogConfigurationPacket`.
    ///
    /// Ported from: `Dialog(Optional<GeyserSession>, NbtMap)` (base fields) combined with
    /// `Dialog.readDialogFromNbt` (type dispatch) and each concrete subclass's constructor
    /// (`NoticeDialog`, `ConfirmationDialog`, `MultiActionDialog`, `ServerLinksDialog`,
    /// `DialogListDialog`) for the type-specific button/exit-action fields.
    ///
    /// `DialogListDialog`'s `dialogs` field references the `minecraft:dialog` registry
    /// (`JavaRegistries.DIALOG`), which this port has not yet implemented (see
    /// `DialogManager::open_dialog_by_key`) - dialog-list entries are not resolvable yet, so
    /// this returns a dialog with no list buttons and logs that explicitly rather than
    /// guessing at content.
    pub fn from_nbt(session: &GeyserSession, nbt: &nbtx::Value) -> Option<Self> {
        let map = match nbt {
            nbtx::Value::Compound(map) => map,
            _ => return None,
        };

        let type_str = nbt_get_string(map, "type")?;
        let dialog_type = DialogType::from_str(type_str)?;

        let title =
            MessageTranslator::convert_from_nullable_nbt_tag(session, map.get("title"))
                .unwrap_or_default();
        let external_title =
            MessageTranslator::convert_from_nullable_nbt_tag(session, map.get("external_title"));
        let can_close_with_escape = nbt_get_bool(map, "can_close_with_escape", true);
        let after_action = nbt_get_string(map, "after_action")
            .map(AfterAction::from_str)
            .unwrap_or(AfterAction::Close);

        let labels = Self::parse_body_nbt(session, map.get("body"));

        let inputs = nbt_get_list(map, "inputs")
            .map(|list| {
                let json_list: Vec<serde_json::Value> = list
                    .iter()
                    .filter_map(MessageTranslator::nbt_to_json)
                    .collect();
                DialogInput::read_list(&json_list)
            })
            .unwrap_or_default();
        let default_inputs = ParsedInputs::new();

        let exit_action = || map.get("exit_action").and_then(|v| DialogButton::from_nbt(session, v));

        let (buttons, on_cancel) = match dialog_type {
            DialogType::Notice => {
                let button = map.get("action").and_then(|v| DialogButton::from_nbt(session, v));
                (button.clone().into_iter().collect(), button)
            }
            DialogType::Confirmation => {
                let yes = map.get("yes").and_then(|v| DialogButton::from_nbt(session, v));
                let no = map.get("no").and_then(|v| DialogButton::from_nbt(session, v));
                (yes.into_iter().chain(no.clone()).collect(), no)
            }
            DialogType::MultiAction => {
                let buttons = nbt_get_list(map, "actions")
                    .map(|list| DialogButton::read_list_nbt(session, list))
                    .unwrap_or_default();
                let exit = exit_action();
                (buttons, exit)
            }
            DialogType::ServerLinks => {
                let buttons: Vec<DialogButton> = session
                    .server_links()
                    .iter()
                    .map(|link| server_link_button(link))
                    .collect();
                let exit = exit_action();
                (buttons, exit)
            }
            DialogType::DialogList => {
                tracing::warn!(
                    "dialog_list dialog received but the minecraft:dialog registry isn't ported \
                     yet - showing it with no list entries"
                );
                let exit = exit_action();
                (Vec::new(), exit)
            }
        };
        let exit_button = on_cancel.clone();

        Some(Self {
            dialog_type,
            title,
            external_title,
            can_close_with_escape,
            after_action,
            labels,
            inputs,
            default_inputs,
            buttons,
            on_cancel,
            exit_button,
        })
    }

    /// Parse the `body` field from raw NBT (list, single compound, or absent).
    ///
    /// Ported from: `Dialog`'s constructor `switch (bodyTag)` and `readBody` - only the
    /// `minecraft:plain_message` body type is renderable in a Bedrock form (matches Java:
    /// item-display bodies are dropped).
    fn parse_body_nbt(session: &GeyserSession, body: Option<&nbtx::Value>) -> Vec<String> {
        match body {
            None => Vec::new(),
            Some(nbtx::Value::List(list)) => list
                .iter()
                .filter_map(|tag| Self::parse_body_entry_nbt(session, tag))
                .collect(),
            Some(tag @ nbtx::Value::Compound(_)) => {
                Self::parse_body_entry_nbt(session, tag).into_iter().collect()
            }
            _ => Vec::new(),
        }
    }

    /// Ported from: `Dialog.readBody(Optional<GeyserSession>, NbtMap)`.
    fn parse_body_entry_nbt(session: &GeyserSession, tag: &nbtx::Value) -> Option<String> {
        let map = match tag {
            nbtx::Value::Compound(map) => map,
            _ => return None,
        };
        let type_str = nbt_get_string(map, "type")?;
        let key = MinecraftKey::parse(type_str);
        if key.path() != "plain_message" {
            // Other body types (e.g. item display) can't be shown in a Bedrock form.
            return None;
        }
        MessageTranslator::convert_from_nullable_nbt_tag(session, map.get("contents"))
    }

    /// Check if this dialog has inputs
    pub fn has_inputs(&self) -> bool {
        !self.inputs.is_empty()
    }

    /// Get the title for the form
    pub fn form_title(&self) -> &str {
        &self.title
    }

    /// Get the body text (joined with newlines)
    pub fn body_text(&self) -> String {
        self.labels.join("\n\n")
    }
}

/// Ported from: `NbtMap.getString(String)` (returns `""` when absent/wrong type in Java, but
/// callers here treat absence as `None` since dialog-required keys are checked with `?`).
fn nbt_get_string<'a>(map: &'a HashMap<String, nbtx::Value>, key: &str) -> Option<&'a str> {
    match map.get(key) {
        Some(nbtx::Value::String(s)) => Some(s.as_str()),
        _ => None,
    }
}

/// Ported from: `NbtMap.getBoolean(String, boolean)`.
fn nbt_get_bool(map: &HashMap<String, nbtx::Value>, key: &str, default: bool) -> bool {
    match map.get(key) {
        Some(nbtx::Value::Byte(b)) => *b != 0,
        _ => default,
    }
}

/// Ported from: `NbtMap.getList(String, NbtType)`.
fn nbt_get_list<'a>(map: &'a HashMap<String, nbtx::Value>, key: &str) -> Option<&'a Vec<nbtx::Value>> {
    match map.get(key) {
        Some(nbtx::Value::List(list)) => Some(list),
        _ => None,
    }
}

/// Build the Bedrock form button for one `session.getServerLinks()` entry.
///
/// Ported from: `ServerLinksDialog.linkDisplayName` - predefined link types use a locale
/// key resolved client-side (e.g. `known_server_link.website`); custom links use their
/// server-provided label text directly.
fn server_link_button(link: &crate::translator::protocol::java::ServerLink) -> DialogButton {
    use super::action::{DialogAction, OpenUrl};
    use crate::translator::protocol::java::ServerLinkType;

    let label = match link.link_type {
        Some(known) => {
            // BUG_REPORT is special-cased to "report_bug", every other variant is its
            // Java enum constant name lowercased.
            let link_name = match known {
                ServerLinkType::BugReport => "report_bug",
                ServerLinkType::CommunityGuidelines => "community_guidelines",
                ServerLinkType::Support => "support",
                ServerLinkType::Status => "status",
                ServerLinkType::Feedback => "feedback",
                ServerLinkType::Community => "community",
                ServerLinkType::Website => "website",
                ServerLinkType::Forums => "forums",
                ServerLinkType::News => "news",
                ServerLinkType::Announcements => "announcements",
            };
            format!("known_server_link.{link_name}")
        }
        None => link.label.clone().unwrap_or_else(|| link.url.clone()),
    };

    DialogButton::new(label, Some(DialogAction::OpenUrl(OpenUrl { url: link.url.clone() })))
}

impl Default for Dialog {
    fn default() -> Self {
        Self {
            dialog_type: DialogType::Notice,
            title: String::new(),
            external_title: None,
            can_close_with_escape: true,
            after_action: AfterAction::Close,
            labels: Vec::new(),
            inputs: Vec::new(),
            default_inputs: ParsedInputs::new(),
            buttons: Vec::new(),
            on_cancel: None,
            exit_button: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_after_action_from_str() {
        assert_eq!(AfterAction::from_str("close"), AfterAction::Close);
        assert_eq!(AfterAction::from_str("none"), AfterAction::None);
        assert_eq!(AfterAction::from_str("wait_for_response"), AfterAction::WaitForResponse);
        assert_eq!(AfterAction::from_str("CLOSE"), AfterAction::Close);
        assert_eq!(AfterAction::from_str("unknown"), AfterAction::Close);
    }

    #[test]
    fn test_dialog_type_from_str() {
        assert_eq!(DialogType::from_str("minecraft:notice"), Some(DialogType::Notice));
        assert_eq!(DialogType::from_str("minecraft:confirmation"), Some(DialogType::Confirmation));
        assert_eq!(DialogType::from_str("notice"), Some(DialogType::Notice));
    }

    #[test]
    fn test_dialog_default() {
        let dialog = Dialog::default();
        assert_eq!(dialog.dialog_type, DialogType::Notice);
        assert!(dialog.can_close_with_escape);
        assert_eq!(dialog.after_action, AfterAction::Close);
    }
}
