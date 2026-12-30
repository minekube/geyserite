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

use geyserite_protocol_java::nesting;
use geyserite_protocol_java::packets::clientbound::{DialogHolder, ServerLinkEntry, ServerLinkType};
use nbtx::Value;
use serde_json::json;

use crate::registry::java::reader::Context;
use crate::registry::java::{JavaRegistries, JavaRegistryProvider};
use crate::session::cache::tags::GeyserHolderSet;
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
#[derive(Debug)]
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

#[derive(Debug)]
enum Kind {
    Notice(DialogButton),
    Confirmation { yes: DialogButton, no: DialogButton },
    MultiAction(Vec<DialogButton>),
    ServerLinks,
    List(GeyserHolderSet<Arc<Dialog>>),
}

impl Dialog {
    pub fn read(context: &Context) -> Result<Arc<Self>, String> {
        Self::from_nbt(context.registries, context.data()?).map(Arc::new)
    }

    pub fn from_holder(registries: &JavaRegistryProvider, dialog: &DialogHolder) -> Result<Arc<Self>, String> {
        match dialog {
            DialogHolder::RegistryId(id) => {
                let dialog = registries.registry(JavaRegistries::DIALOG).get(*id);
                dialog.cloned().ok_or_else(|| "it isn't in the registry".to_string())
            }
            DialogHolder::Custom(dialog) => Self::from_nbt(registries, dialog).map(Arc::new),
        }
    }

    pub fn from_key(registries: &JavaRegistryProvider, key: &str) -> Result<Arc<Self>, String> {
        let dialog = registries.registry(JavaRegistries::DIALOG).get_by_key(key);
        dialog.cloned().ok_or_else(|| "it isn't in the registry".to_string())
    }

    /// The links of the server. Not from its registry, as an older one has no such dialog
    pub fn of_server_links() -> Arc<Self> {
        Arc::new(Self {
            title: translatable("menu.server_links.title"),
            external_title: None,
            can_close_with_escape: true,
            after_action: AfterAction::Close,
            labels: Vec::new(),
            inputs: Vec::new(),
            kind: Kind::ServerLinks,
            exit_action: None,
        })
    }

    fn from_nbt(registries: &JavaRegistryProvider, dialog: &Value) -> Result<Self, String> {
        // A list of dialogs can have the dialogs in it, which can be lists themselves
        let _level = nesting::enter().map_err(|_| "it is nested too deeply")?;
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
                    "minecraft:dialog_list" => {
                        let dialogs = map.get("dialogs");
                        Kind::List(GeyserHolderSet::read(registries, JavaRegistries::DIALOG, dialogs)?)
                    }
                    _ => return Err(format!("it has the unknown type {kind}")),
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
            Kind::ServerLinks => session.server_links().into_iter().map(server_link_button).collect(),
            Kind::List(dialogs) => {
                let show = |dialog: &Arc<Dialog>| DialogButton {
                    label: dialog.external_title.as_ref().unwrap_or(&dialog.title).clone(),
                    action: Some(DialogAction::ShowDialog(dialog.clone())),
                };
                dialogs.resolve(&session.java_registries()).into_iter().map(show).collect()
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
