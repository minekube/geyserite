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

use geyserite_protocol_java::data::{NbtComponentSerializer, ResourceKey};
use geyserite_protocol_java::packets::clientbound::{DialogHolder, ServerLinkEntry, ServerLinkType};
use nbtx::Value;
use serde_json::json;

use crate::session::cache::registry::JavaRegistries;
use crate::session::cache::RegistryCache;
use crate::session::GeyserSession;
use crate::util::nbt_map::{as_compound, NbtMapExt};
use crate::util::MinecraftKey;

use super::action::DialogAction;
use super::button::DialogButton;
use super::component;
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

/// Its texts are components in JSON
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
    List(DialogSet),
}

/// Ported from: org/geysermc/geyser/session/cache/tags/GeyserHolderSet.java
enum DialogSet {
    Tag(String),
    Holders(Vec<Holder>),
}

enum Holder {
    /// The ID of a dialog in the registry
    Id(i32),
    Inline(Arc<Dialog>),
}

impl Dialog {
    pub fn from_holder(registries: &RegistryCache, dialog: &DialogHolder) -> Result<Self, &'static str> {
        match dialog {
            DialogHolder::RegistryId(id) => Self::from_id(registries, *id),
            DialogHolder::Custom(dialog) => Self::from_nbt(registries, dialog),
        }
    }

    pub fn from_key(registries: &RegistryCache, key: &str) -> Result<Self, &'static str> {
        Self::from_id(registries, id_of(registries, key)?)
    }

    fn from_id(registries: &RegistryCache, id: i32) -> Result<Self, &'static str> {
        Self::from_nbt(registries, registries.dialog(id).ok_or("it isn't in the registry")?)
    }

    fn from_nbt(registries: &RegistryCache, dialog: &Value) -> Result<Self, &'static str> {
        let map = as_compound(dialog).ok_or("it isn't a compound")?;
        let button = |key| map.compound(key).map(|map| DialogButton::read(registries, map)).transpose();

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
                labels.push(component(body.get("contents"))?);
            }
        }

        let mut exit_action = None;
        let kind = match MinecraftKey::parse(map.string("type")).to_string().as_str() {
            "minecraft:notice" => {
                let ok = || DialogButton { label: translatable("gui.ok"), action: None };
                Kind::Notice(button("action")?.unwrap_or_else(ok))
            }
            "minecraft:confirmation" => Kind::Confirmation {
                yes: button("yes")?.ok_or("there is no button for yes")?,
                no: button("no")?.ok_or("there is no button for no")?,
            },
            kind => {
                exit_action = button("exit_action")?;
                match kind {
                    "minecraft:multi_action" => {
                        Kind::MultiAction(DialogButton::read_list(registries, map.compounds("actions"))?)
                    }
                    "minecraft:server_links" => Kind::ServerLinks,
                    "minecraft:dialog_list" => Kind::List(DialogSet::read(registries, map.get("dialogs"))?),
                    _ => return Err("it has an unknown type"),
                }
            }
        };

        Ok(Self {
            title: component(map.get("title"))?,
            external_title: map.get("external_title").map(|title| component(Some(title))).transpose()?,
            can_close_with_escape: map.bool_or("can_close_with_escape", true),
            after_action: match map.string("after_action") {
                "none" => AfterAction::None,
                "wait_for_response" => AfterAction::WaitForResponse,
                _ => AfterAction::Close,
            },
            labels,
            inputs: map
                .compounds("inputs")
                .map(|input| DialogInput::read(input).map(Arc::new))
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
                session.server_links().into_iter().map(server_link_button).collect()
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
    /// Ported from: `GeyserHolderSet.readHolderSet`
    fn read(registries: &RegistryCache, tag: Option<&Value>) -> Result<Self, &'static str> {
        let holder = |tag: &Value| match tag {
            Value::String(key) => id_of(registries, key).map(Holder::Id),
            dialog => Dialog::from_nbt(registries, dialog).map(|dialog| Holder::Inline(Arc::new(dialog))),
        };
        Ok(match tag {
            None => Self::Holders(Vec::new()),
            Some(Value::String(key)) if key.is_empty() => Self::Holders(Vec::new()),
            Some(Value::String(key)) if key.starts_with('#') => Self::Tag(key[1..].to_string()),
            // The list can have both keys and dialogs
            Some(Value::List(dialogs)) => {
                let dialogs = dialogs.iter().map(NbtComponentSerializer::unwrap_list_element);
                Self::Holders(dialogs.map(holder).collect::<Result<_, _>>()?)
            }
            Some(dialog) => Self::Holders(vec![holder(dialog)?]),
        })
    }

    fn resolve(&self, session: &GeyserSession) -> Vec<Arc<Dialog>> {
        let holders = match self {
            Self::Tag(tag) => return dialogs_with_tag(session, tag),
            Self::Holders(holders) => holders,
        };
        let registries = session.registry_cache().read();
        let dialog = |holder: &Holder| match holder {
            Holder::Id(id) => read_registered(&registries, *id),
            Holder::Inline(dialog) => Some(dialog.clone()),
        };
        holders.iter().filter_map(dialog).collect()
    }
}

fn id_of(registries: &RegistryCache, key: &str) -> Result<i32, &'static str> {
    let key = MinecraftKey::parse(key).to_string();
    registries.network_id(JavaRegistries::DIALOG, &key).ok_or("it isn't in the registry")
}

/// The dialogs of the registry that have a tag
pub fn dialogs_with_tag(session: &GeyserSession, tag: &str) -> Vec<Arc<Dialog>> {
    let key = |key: &str| {
        let key = MinecraftKey::parse(key);
        ResourceKey::new(key.namespace(), key.path())
    };
    let ids = session.tag_cache().get_raw(&key(JavaRegistries::DIALOG), &key(tag));
    let registries = session.registry_cache().read();
    ids.into_iter().filter_map(|id| read_registered(&registries, id)).collect()
}

fn read_registered(registries: &RegistryCache, id: i32) -> Option<Arc<Dialog>> {
    let log = |error: &&'static str| tracing::error!("Unable to read a dialog of the server: {error}");
    Dialog::from_id(registries, id).inspect_err(log).ok().map(Arc::new)
}

/// The JSON of a component that has a translation
fn translatable(key: &str) -> String {
    json!({ "translate": key }).to_string()
}

fn server_link_button(link: ServerLinkEntry) -> DialogButton {
    let label = match link.link_type {
        ServerLinkType::BuiltIn(id) => {
            let name = usize::try_from(id).ok().and_then(|id| KNOWN_LINKS.get(id));
            translatable(&format!("known_server_link.{}", name.copied().unwrap_or_default()))
        }
        ServerLinkType::Custom(label) => label,
    };
    DialogButton { label, action: Some(DialogAction::OpenUrl(link.url)) }
}
