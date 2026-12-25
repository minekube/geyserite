//! What a button of a dialog does
//!
//! Ported from: org/geysermc/geyser/session/dialog/action/DialogAction.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/dialog/action/DialogAction.java

use std::sync::Arc;

use geyserite_protocol_java::packets::clientbound::DialogHolder;
use geyserite_protocol_java::packets::serverbound::ServerboundCustomClickActionPacket;
use nbtx::Value;

use crate::registry::java::{JavaRegistries, JavaRegistryProvider};
use crate::session::GeyserSession;
use crate::util::nbt_map::{Compound, NbtMapExt};
use crate::util::MinecraftKey;

use super::dialog::Dialog;
use super::input::ParsedInputs;

#[derive(Debug, Clone)]
pub enum DialogAction {
    OpenUrl(String),
    RunCommand(String),
    ShowDialog(Arc<Dialog>),
    ShowUnreadDialog(DialogHolder),
    Custom { id: String, payload: Compound },
    DynamicRunCommand(CommandTemplate),
    DynamicCustom { id: String, additions: Compound },
}

impl DialogAction {
    /// `None` for actions that aren't supported: `suggest_command`, `change_page` and `copy_to_clipboard`
    pub fn read(registries: &JavaRegistryProvider, map: &Compound) -> Result<Option<Self>, String> {
        let id = || MinecraftKey::parse(map.string("id")).to_string();
        let compound = |key| map.compound(key).cloned().unwrap_or_default();
        Ok(Some(match MinecraftKey::parse(map.string("type")).to_string().as_str() {
            "minecraft:open_url" => Self::OpenUrl(map.string("url").to_string()),
            "minecraft:run_command" => Self::RunCommand(map.string("command").to_string()),
            "minecraft:show_dialog" => match map.get("dialog") {
                Some(dialog @ Value::Compound(_)) => Self::ShowUnreadDialog(DialogHolder::Custom(dialog.clone())),
                Some(Value::String(key)) => {
                    let id = registries.registry(JavaRegistries::DIALOG).id(key);
                    let id = id.ok_or_else(|| format!("a button shows the unknown dialog {key}"))?;
                    Self::ShowUnreadDialog(DialogHolder::RegistryId(id))
                }
                _ => return Err("the dialog of a show_dialog action is neither a dialog nor a key".to_string()),
            },
            "minecraft:custom" => Self::Custom { id: id(), payload: compound("payload") },
            "minecraft:dynamic/run_command" => {
                Self::DynamicRunCommand(CommandTemplate::read(map.string("template"))?)
            }
            "minecraft:dynamic/custom" => Self::DynamicCustom { id: id(), additions: compound("additions") },
            _ => return Ok(None),
        }))
    }

    /// The command that this action runs, without the slash
    pub fn command(&self, inputs: &ParsedInputs) -> Option<String> {
        let command = match self {
            Self::RunCommand(command) => command.clone(),
            Self::DynamicRunCommand(template) => template.fill_in(inputs),
            _ => return None,
        };
        Some(command.strip_prefix('/').map(str::to_string).unwrap_or(command))
    }
}

/// Tells the server that a button was clicked
pub fn send_custom_action(session: &GeyserSession, id: &str, payload: Compound) {
    session.send_java_packet(&ServerboundCustomClickActionPacket {
        id: id.to_string(),
        payload: Some(Value::Compound(payload)),
    });
}

/// A command with variables that are replaced by what the player filled in, for example
/// `/say hey everyone, $(your_name) is super cool!`
#[derive(Debug, Clone, PartialEq)]
pub struct CommandTemplate {
    /// The text before each variable and the name of the variable
    variables: Vec<(String, String)>,
    /// The text after the last variable
    end: String,
}

impl CommandTemplate {
    fn read(command: &str) -> Result<Self, &'static str> {
        let mut variables = Vec::new();
        let mut rest = command;
        while let Some((text, after)) = rest.split_once("$(") {
            let (name, after) = after.split_once(')').ok_or("the template of a command ends with an open variable")?;
            variables.push((text.to_string(), name.to_string()));
            rest = after;
        }
        if variables.is_empty() {
            return Err("the template of a command has no variables");
        }
        Ok(Self { variables, end: rest.to_string() })
    }

    fn fill_in(&self, inputs: &ParsedInputs) -> String {
        let mut command = String::new();
        for (text, variable) in &self.variables {
            command += text;
            command += &inputs.substitution(variable);
        }
        command + &self.end
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_template_is_split_at_its_variables() {
        let template = CommandTemplate::read("/pay $$(who) $5 $(amount)!").unwrap();
        let variables = [("/pay $", "who"), (" $5 ", "amount")];
        assert_eq!(template.variables, variables.map(|(text, name)| (text.to_string(), name.to_string())));
        assert_eq!(template.end, "!");
        // A variable that isn't there is empty
        assert_eq!(template.fill_in(&ParsedInputs::default()), "/pay $ $5 !");
        assert!(CommandTemplate::read("/pay").is_err());
        assert!(CommandTemplate::read("/pay $(who").is_err());
    }
}
