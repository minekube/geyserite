//! Dialogs of the Java server
//!
//! Ported from: org/geysermc/geyser/session/dialog/Dialog.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/dialog/Dialog.java
//! Ported from: org/geysermc/geyser/session/dialog/DialogWithButtons.java
//! Ported from: org/geysermc/geyser/session/dialog/NoticeDialog.java
//! Ported from: org/geysermc/geyser/session/dialog/ConfirmationDialog.java
//! Ported from: org/geysermc/geyser/session/dialog/MultiActionDialog.java
//! Ported from: org/geysermc/geyser/session/dialog/ServerLinksDialog.java
//! Ported from: org/geysermc/geyser/session/dialog/DialogListDialog.java

use std::sync::Arc;

use geyserite_protocol_java::data::ResourceKey;
use geyserite_protocol_java::nesting;
use geyserite_protocol_java::packets::clientbound::{ServerLinkEntry, ServerLinkType};
use nbtx::Value;

use crate::session::cache::registry::JavaRegistries;
use crate::session::GeyserSession;
use crate::translator::text::{convert_message, MessageTranslator};
use crate::util::nbt_map::{as_compound, Compound, NbtMapExt};
use crate::util::MinecraftKey;

use super::action::DialogAction;
use super::button::DialogButton;
use super::input::{DialogInput, ParsedInputs};

/// The names of the links that Java knows, in their order
const KNOWN_LINKS: [&str; 10] = [
    "report_bug",
    "community_guidelines",
    "support",
    "status",
    "feedback",
    "community",
    "website",
    "forums",
    "news",
    "announcements",
];

/// What happens after a button was clicked
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AfterAction {
    Close,
    None,
    WaitForResponse,
}

pub struct Dialog {
    pub title: String,
    external_title: Option<String>,
    pub can_close_with_escape: bool,
    pub after_action: AfterAction,
    pub labels: Vec<String>,
    pub inputs: Vec<Arc<DialogInput>>,
    kind: Kind,
    /// Only dialogs with several buttons have one
    exit_action: Option<DialogButton>,
}

enum Kind {
    Notice(DialogButton),
    Confirmation { yes: DialogButton, no: DialogButton },
    MultiAction(Vec<DialogButton>),
    ServerLinks,
    /// The keys of other dialogs or the dialogs themselves
    List(DialogSet),
}

/// Ported from: org/geysermc/geyser/session/cache/tags/GeyserHolderSet.java
enum DialogSet {
    Tag(String),
    Keys(Vec<String>),
    Inline(Vec<Arc<Dialog>>),
}

impl Dialog {
    /// Reads a dialog that is either in NBT or the key of one in the registry
    pub fn from_nbt(session: &GeyserSession, dialog: &Value) -> Result<Self, &'static str> {
        match dialog {
            Value::Compound(map) => Self::read(session, map),
            Value::String(key) => Self::from_key(session, key),
            _ => Err("it is neither a dialog nor a key"),
        }
    }

    pub fn from_key(session: &GeyserSession, key: &str) -> Result<Self, &'static str> {
        let key = MinecraftKey::parse(key).to_string();
        let id = session.registry_cache().read().network_id(JavaRegistries::DIALOG, &key);
        Self::from_id(session, id.unwrap_or(-1))
    }

    pub fn from_id(session: &GeyserSession, id: i32) -> Result<Self, &'static str> {
        let dialog = session.registry_cache().read().dialog(id).cloned();
        Self::read(session, dialog.as_ref().and_then(as_compound).ok_or("it isn't in the registry")?)
    }

    fn read(session: &GeyserSession, map: &Compound) -> Result<Self, &'static str> {
        // A list of dialogs can have the dialogs in it, which can be lists themselves
        let _level = nesting::enter().map_err(|_| "it is nested too deeply")?;
        let text = |key| MessageTranslator::convert_from_nullable_nbt_tag(session, map.get(key));
        let button = |key| map.compound(key).map(|map| DialogButton::read(session, map)).transpose();

        let mut labels = Vec::new();
        let bodies = match map.get("body") {
            None => &[],
            Some(Value::List(bodies)) => bodies.as_slice(),
            Some(body) => std::slice::from_ref(body),
        };
        for body in bodies {
            let body = as_compound(body).ok_or("a body isn't a compound")?;
            // The other type is an item, a form can't show that
            if MinecraftKey::parse(body.string("type")).to_string() == "minecraft:plain_message" {
                labels.extend(MessageTranslator::convert_from_nullable_nbt_tag(session, body.get("contents")));
            }
        }

        let mut exit_action = None;
        let kind = match MinecraftKey::parse(map.string("type")).to_string().as_str() {
            "minecraft:notice" => {
                let ok = DialogButton { label: "gui.ok".to_string(), action: None };
                let mut button = button("action")?.unwrap_or(ok);
                if button.label.is_empty() {
                    button.label = "gui.ok".to_string();
                }
                Kind::Notice(button)
            }
            "minecraft:confirmation" => Kind::Confirmation {
                yes: button("yes")?.ok_or("there is no button for yes")?,
                no: button("no")?.ok_or("there is no button for no")?,
            },
            kind => {
                exit_action = button("exit_action")?;
                match kind {
                    "minecraft:multi_action" => {
                        Kind::MultiAction(DialogButton::read_list(session, map.compounds("actions"))?)
                    }
                    "minecraft:server_links" => Kind::ServerLinks,
                    "minecraft:dialog_list" => Kind::List(DialogSet::read(session, map.get("dialogs"))?),
                    _ => return Err("it has an unknown type"),
                }
            }
        };

        Ok(Self {
            title: text("title").unwrap_or_default(),
            external_title: text("external_title"),
            can_close_with_escape: map.bool_or("can_close_with_escape", true),
            after_action: match map.string("after_action") {
                "none" => AfterAction::None,
                "wait_for_response" => AfterAction::WaitForResponse,
                _ => AfterAction::Close,
            },
            labels,
            inputs: map
                .compounds("inputs")
                .map(|input| DialogInput::read(session, input).map(Arc::new))
                .collect::<Result<_, _>>()?,
            kind,
            exit_action,
        })
    }

    /// The only button of a dialog without a choice
    pub fn notice_button(&self) -> Option<&DialogButton> {
        match &self.kind {
            Kind::Notice(button) => Some(button),
            _ => None,
        }
    }

    pub fn buttons(&self, session: &GeyserSession) -> Vec<DialogButton> {
        let mut buttons = match &self.kind {
            Kind::Notice(button) => vec![button.clone()],
            Kind::Confirmation { yes, no } => vec![yes.clone(), no.clone()],
            Kind::MultiAction(buttons) => buttons.clone(),
            Kind::ServerLinks => {
                session.server_links().into_iter().map(|link| server_link_button(session, link)).collect()
            }
            Kind::List(dialogs) => {
                let show = |dialog: Arc<Dialog>| DialogButton {
                    label: dialog.external_title.as_ref().unwrap_or(&dialog.title).clone(),
                    action: Some(DialogAction::ShowDialog(dialog)),
                };
                dialogs.resolve(session).into_iter().map(show).collect()
            }
        };
        buttons.extend(self.exit_action.clone());
        buttons
    }

    /// The button that counts as clicked when the player closes the dialog
    pub fn on_cancel(&self) -> Option<&DialogButton> {
        match &self.kind {
            Kind::Notice(button) => Some(button),
            Kind::Confirmation { no, .. } => Some(no),
            _ => self.exit_action.as_ref(),
        }
    }

    pub fn default_inputs(&self) -> ParsedInputs {
        ParsedInputs::defaults(&self.inputs)
    }
}

impl DialogSet {
    fn read(session: &GeyserSession, tag: Option<&Value>) -> Result<Self, &'static str> {
        let inline = |dialog| Dialog::from_nbt(session, dialog).map(Arc::new);
        Ok(match tag {
            None => Self::Keys(Vec::new()),
            Some(Value::String(key)) => match key.strip_prefix('#') {
                Some(tag) => Self::Tag(tag.to_string()),
                None if key.is_empty() => Self::Keys(Vec::new()),
                None => Self::Keys(vec![key.clone()]),
            },
            Some(dialog @ Value::Compound(_)) => Self::Inline(vec![inline(dialog)?]),
            Some(Value::List(dialogs)) if matches!(dialogs.first(), Some(Value::Compound(_))) => {
                Self::Inline(dialogs.iter().map(inline).collect::<Result<_, _>>()?)
            }
            Some(Value::List(keys)) => {
                let key = |key: &Value| match key {
                    Value::String(key) => Ok(key.clone()),
                    _ => Err("a dialog in a list is neither a dialog nor a key"),
                };
                Self::Keys(keys.iter().map(key).collect::<Result<_, _>>()?)
            }
            Some(_) => return Err("the list of dialogs is invalid"),
        })
    }

    fn resolve(&self, session: &GeyserSession) -> Vec<Arc<Dialog>> {
        let read: Vec<_> = match self {
            Self::Inline(dialogs) => return dialogs.clone(),
            Self::Tag(tag) => return dialogs_with_tag(session, tag),
            Self::Keys(keys) => keys.iter().map(|key| Dialog::from_key(session, key)).collect(),
        };
        without_errors(read)
    }
}

/// The dialogs of the registry that have a tag
pub fn dialogs_with_tag(session: &GeyserSession, tag: &str) -> Vec<Arc<Dialog>> {
    let key = |key: &str| {
        let key = MinecraftKey::parse(key);
        ResourceKey::new(key.namespace(), key.path())
    };
    let ids = session.tag_cache().get_raw(&key(JavaRegistries::DIALOG), &key(tag));
    without_errors(ids.into_iter().map(|id| Dialog::from_id(session, id)).collect())
}

fn without_errors(dialogs: Vec<Result<Dialog, &'static str>>) -> Vec<Arc<Dialog>> {
    let log = |error: &&'static str| tracing::error!("Unable to read a dialog of the server: {error}");
    dialogs.into_iter().filter_map(|dialog| dialog.inspect_err(log).ok()).map(Arc::new).collect()
}

fn server_link_button(session: &GeyserSession, link: ServerLinkEntry) -> DialogButton {
    let label = match link.link_type {
        ServerLinkType::BuiltIn(id) => {
            let name = usize::try_from(id).ok().and_then(|id| KNOWN_LINKS.get(id));
            format!("known_server_link.{}", name.copied().unwrap_or_default())
        }
        ServerLinkType::Custom(label) => convert_message(&label, &session.locale()),
    };
    DialogButton { label, action: Some(DialogAction::OpenUrl(link.url)) }
}
