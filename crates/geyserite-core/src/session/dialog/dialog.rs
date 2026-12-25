//! The dialogs and the forms that show them
//!
//! Ported from: org/geysermc/geyser/session/dialog/Dialog.java
//! Ported from: org/geysermc/geyser/session/dialog/DialogWithButtons.java
//! Ported from: org/geysermc/geyser/session/dialog/NoticeDialog.java
//! Ported from: org/geysermc/geyser/session/dialog/ConfirmationDialog.java
//! Ported from: org/geysermc/geyser/session/dialog/MultiActionDialog.java
//! Ported from: org/geysermc/geyser/session/dialog/ServerLinksDialog.java
//! Ported from: org/geysermc/geyser/session/dialog/DialogListDialog.java
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/session/dialog

use std::sync::Arc;

use geyserite_protocol_java::data::ResourceKey;
use nbtx::Value;
use serde_json::{json, Value as Component};

use super::action::DialogAction;
use super::button::DialogButton;
use super::holder::DialogHolder;
use super::input::{DialogInput, ParsedInputs};
use crate::session::cache::{FormResponse, FormValue};
use crate::session::{CustomFormElement, FormButton, GeyserSession};
use crate::text::GeyserLocale;
use crate::translator::protocol::java::server_links::ServerLink;
use crate::translator::text::{convert_component, MessageTranslator};
use crate::util::nbt_map::{as_compound, Compound, NbtMapExt};
use crate::util::MinecraftKey;

/// What happens after a button was used
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AfterAction {
    Close,
    /// The dialog stays open
    None,
    /// The server is expected to send another dialog
    WaitForResponse,
}

#[derive(Debug, Clone)]
pub struct Dialog {
    title: Component,
    external_title: Option<Component>,
    pub(super) can_close_with_escape: bool,
    pub(super) after_action: AfterAction,
    labels: Vec<Component>,
    inputs: Vec<Arc<DialogInput>>,
    buttons: DialogButtons,
    /// The last button of dialogs that can have any number of buttons
    exit_action: Option<DialogButton>,
}

/// The type of a dialog decides where its buttons come from.
#[derive(Debug, Clone)]
enum DialogButtons {
    Notice(DialogButton),
    Confirmation { yes: DialogButton, no: DialogButton },
    MultiAction(Vec<DialogButton>),
    ServerLinks,
    DialogList(DialogSet),
}

/// A dialog that is only looked up or read when it is needed
#[derive(Debug, Clone)]
pub enum DialogReference {
    /// The network ID in the dialog registry
    Id(i32),
    Key(String),
    Inline(Value),
}

/// Ported from: `GeyserHolderSet.readHolderSet`
#[derive(Debug, Clone)]
enum DialogSet {
    Tag(String),
    Dialogs(Vec<DialogReference>),
}

impl DialogReference {
    pub fn key(key: &str) -> Self {
        Self::Key(MinecraftKey::parse(key).as_string())
    }

    pub(super) fn resolve(&self, session: &GeyserSession) -> Result<Dialog, String> {
        let registry = session.registry_cache().read();
        let dialog = match self {
            Self::Id(id) => usize::try_from(*id).ok().and_then(|id| registry.dialogs().get(id)).map(|(_, it)| it.clone()),
            Self::Key(key) => registry.dialogs().iter().find(|(it, _)| it == key).map(|(_, it)| it.clone()),
            Self::Inline(dialog) => return Dialog::read(dialog),
        };
        drop(registry);
        Dialog::read(&dialog.ok_or("it is not in the registry of the server")?)
    }
}

impl DialogSet {
    fn read(tag: Option<&Value>) -> Self {
        let reference = |tag: &Value| match tag {
            Value::String(key) => DialogReference::key(key),
            inline => DialogReference::Inline(inline.clone()),
        };
        match tag {
            None => Self::Dialogs(Vec::new()),
            Some(Value::String(set)) if set.is_empty() => Self::Dialogs(Vec::new()),
            Some(Value::String(set)) if set.starts_with('#') => Self::Tag(set[1..].to_string()),
            // Lists with different types have the strings in a map with an empty name
            Some(Value::List(list)) => Self::Dialogs(
                list.iter().map(|tag| reference(as_compound(tag).and_then(|map| map.get("")).unwrap_or(tag))).collect(),
            ),
            Some(tag) => Self::Dialogs(vec![reference(tag)]),
        }
    }

    fn resolve(&self, session: &GeyserSession) -> Vec<DialogReference> {
        match self {
            Self::Tag(tag) => tagged_dialogs(session, tag),
            Self::Dialogs(dialogs) => dialogs.clone(),
        }
    }
}

/// The dialogs that have a tag
pub(crate) fn tagged_dialogs(session: &GeyserSession, tag: &str) -> Vec<DialogReference> {
    let tag = MinecraftKey::parse(tag);
    let ids = session
        .tag_cache()
        .get_raw(&ResourceKey::minecraft("dialog"), &ResourceKey::new(tag.namespace(), tag.path()));
    ids.into_iter().map(DialogReference::Id).collect()
}

/// The text component with this name, or an empty one
pub(super) fn component(map: &Compound, key: &str) -> Component {
    map.get(key).and_then(MessageTranslator::nbt_to_json).unwrap_or_else(|| "".into())
}

/// The parts of the body that a form can show. Items can't be shown.
fn read_body(body: Option<&Value>) -> Result<Vec<Component>, String> {
    let parts = match body {
        None => return Ok(Vec::new()),
        Some(Value::List(parts)) => parts.as_slice(),
        Some(part) => std::slice::from_ref(part),
    };
    let mut labels = Vec::new();
    for part in parts {
        let part = as_compound(part).ok_or("a part of the body is not a map")?;
        if MinecraftKey::parse(part.string("type")).as_string() == "minecraft:plain_message" {
            labels.push(component(part, "contents"));
        }
    }
    Ok(labels)
}

impl Dialog {
    /// Reads a dialog. The errors are safe to log, they don't have any texts of the dialog.
    pub fn read(dialog: &Value) -> Result<Self, String> {
        let map = as_compound(dialog).ok_or("it is not a map")?;
        let button = |key| DialogButton::read(map, key)?.ok_or(format!("it has no {key} button"));

        let kind = MinecraftKey::parse(map.string("type")).as_string();
        let buttons = match kind.as_str() {
            "minecraft:notice" => DialogButtons::Notice(
                DialogButton::read(map, "action")?
                    .unwrap_or_else(|| DialogButton { label: json!({"translate": "gui.ok"}), action: None }),
            ),
            "minecraft:confirmation" => DialogButtons::Confirmation { yes: button("yes")?, no: button("no")? },
            "minecraft:multi_action" => {
                DialogButtons::MultiAction(map.compounds("actions").map(DialogButton::from_map).collect::<Result<_, _>>()?)
            }
            "minecraft:server_links" => DialogButtons::ServerLinks,
            "minecraft:dialog_list" => DialogButtons::DialogList(DialogSet::read(map.get("dialogs"))),
            _ => return Err("its type is unknown".to_string()),
        };
        let exit_action = match buttons {
            DialogButtons::Notice(_) | DialogButtons::Confirmation { .. } => None,
            _ => DialogButton::read(map, "exit_action")?,
        };

        Ok(Self {
            title: component(map, "title"),
            external_title: map.get("external_title").map(|_| component(map, "external_title")),
            can_close_with_escape: map.long_or_none("can_close_with_escape") != Some(0),
            after_action: match map.string("after_action") {
                "none" => AfterAction::None,
                "wait_for_response" => AfterAction::WaitForResponse,
                _ => AfterAction::Close,
            },
            labels: read_body(map.get("body"))?,
            inputs: map.compounds("inputs").map(|it| DialogInput::read(it).map(Arc::new)).collect::<Result<_, _>>()?,
            buttons,
            exit_action,
        })
    }

    pub(super) fn default_inputs(&self) -> ParsedInputs {
        ParsedInputs::defaults(&self.inputs)
    }

    /// The button that is used when the player closes the dialog
    pub(super) fn on_cancel(&self) -> Option<&DialogButton> {
        match &self.buttons {
            DialogButtons::Notice(button) => Some(button),
            DialogButtons::Confirmation { no, .. } => Some(no),
            _ => self.exit_action.as_ref(),
        }
    }

    fn buttons(&self, session: &GeyserSession) -> Vec<DialogButton> {
        let mut buttons = match &self.buttons {
            DialogButtons::Notice(button) => vec![button.clone()],
            DialogButtons::Confirmation { yes, no } => vec![yes.clone(), no.clone()],
            DialogButtons::MultiAction(buttons) => buttons.clone(),
            DialogButtons::ServerLinks => {
                let button = |link: ServerLink| DialogButton {
                    label: link.display_name(),
                    action: Some(DialogAction::OpenUrl(link.url)),
                };
                session.server_links().into_iter().map(button).collect()
            }
            DialogButtons::DialogList(dialogs) => {
                let button = |reference: DialogReference| match reference.resolve(session) {
                    Ok(dialog) => Some(DialogButton {
                        label: dialog.external_title.unwrap_or(dialog.title),
                        action: Some(DialogAction::ShowDialog(reference)),
                    }),
                    Err(error) => {
                        tracing::warn!("Can not show a dialog in a list: {error}");
                        None
                    }
                };
                dialogs.resolve(session).into_iter().filter_map(button).collect()
            }
        };
        buttons.extend(self.exit_action.clone());
        buttons
    }

    /// Sends the form for this dialog, with the inputs the player already made.
    pub(super) fn send_form(&self, session: &GeyserSession, holder: &Arc<DialogHolder>, restored: Option<&ParsedInputs>) {
        let locale = session.locale();
        let title = convert_component(&self.title, &locale);
        let labels = self.labels.iter().map(|label| convert_component(label, &locale));
        let buttons = self.buttons(session);
        let button_labels = buttons.iter().map(|button| convert_component(&button.label, &locale));

        if self.inputs.is_empty() {
            let content = labels.collect::<Vec<_>>().join("\n\n");
            let form_buttons: Vec<_> = button_labels.map(FormButton::new).collect();
            let handler = holder.form_handler(session, move |holder, session, response| {
                let clicked = match response {
                    FormResponse::SimpleButton(index) => usize::try_from(index).ok().and_then(|index| buttons.get(index)),
                    _ => None,
                };
                match clicked {
                    Some(button) => holder.run_button(session, button, ParsedInputs::default()),
                    None => holder.close_dialog(session),
                }
            });
            session.send_dialog_simple_form(&title, &content, &form_buttons, handler);
            return;
        }

        let mut elements: Vec<_> = labels.map(CustomFormElement::label).collect();
        elements.extend(restored.unwrap_or(&self.default_inputs()).elements(&locale));
        // Forms with inputs only have a button to submit them, so the other buttons are in a dropdown
        let select_button = !matches!(self.buttons, DialogButtons::Notice(_));
        if select_button {
            elements.push(CustomFormElement::Dropdown {
                text: GeyserLocale::get_player_locale_string("geyser.dialogs.select_action", &locale, &[]),
                options: button_labels.collect(),
                default: 0,
            });
        }
        let handler = holder.form_handler(session, move |holder, session, response| {
            let dialog = holder.dialog();
            let submitted = match response {
                FormResponse::CustomData(mut values) => {
                    // Labels have no value
                    values.retain(|value| !matches!(value, FormValue::Null));
                    let button = match values.get(dialog.inputs.len()) {
                        Some(FormValue::Number(index)) if select_button => buttons.get(*index as usize),
                        _ if select_button => None,
                        _ => buttons.first(),
                    };
                    button.zip(ParsedInputs::parse(&dialog.inputs, &values))
                }
                _ => None,
            };
            match submitted {
                Some((_, inputs)) if inputs.has_errors(&session.locale()) => {
                    dialog.send_form(session, holder, Some(&inputs));
                }
                Some((button, inputs)) => holder.run_button(session, button, inputs),
                None => holder.close_dialog(session),
            }
        });
        session.send_dialog_custom_form(&title, &elements, handler);
    }
}
