//! What a button of a dialog does
//!
//! Ported from: org/geysermc/geyser/session/dialog/action/DialogAction.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/dialog/action/DialogAction.java

use nbtx::Value;

use super::dialog::DialogReference;
use super::input::ParsedInputs;
use crate::util::nbt_map::{Compound, NbtMapExt};
use crate::util::MinecraftKey;

#[derive(Debug, Clone)]
pub enum DialogAction {
    OpenUrl(String),
    RunCommand(CommandTemplate),
    ShowDialog(DialogReference),
    /// Sends the ID and the data to the server
    Custom { id: String, payload: Compound },
    /// Sends the ID, the inputs of the dialog and the additions to the server
    DynamicCustom { id: String, additions: Compound },
}

impl DialogAction {
    pub(super) fn read(tag: Option<&Value>) -> Result<Option<Self>, String> {
        let Some(Value::Compound(map)) = tag else { return Ok(None) };
        let id = || MinecraftKey::parse(map.string("id")).as_string();
        let compound = |key| map.compound(key).cloned().unwrap_or_default();

        Ok(Some(match MinecraftKey::parse(map.string("type")).as_string().as_str() {
            "minecraft:open_url" => Self::OpenUrl(map.string("url").to_string()),
            "minecraft:run_command" => Self::RunCommand(CommandTemplate::plain(map.string("command"))),
            "minecraft:show_dialog" => Self::ShowDialog(match map.get("dialog") {
                Some(dialog @ Value::Compound(_)) => DialogReference::Inline(dialog.clone()),
                Some(Value::String(key)) => DialogReference::key(key),
                _ => return Err("the dialog of show_dialog is neither a map nor a key".to_string()),
            }),
            "minecraft:custom" => Self::Custom { id: id(), payload: compound("payload") },
            "minecraft:dynamic/run_command" => Self::RunCommand(CommandTemplate::parse(map.string("template"))?),
            "minecraft:dynamic/custom" => Self::DynamicCustom { id: id(), additions: compound("additions") },
            // Bedrock can't do suggest_command, change_page and copy_to_clipboard
            _ => return Ok(None),
        }))
    }
}

/// A command where `$(name)` is replaced with the input of that name
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandTemplate {
    /// The text before each variable, and what is after the last one
    segments: Vec<String>,
    variables: Vec<String>,
}

impl CommandTemplate {
    /// A command without variables
    fn plain(command: &str) -> Self {
        Self { segments: vec![command.to_string()], variables: Vec::new() }
    }

    fn parse(command: &str) -> Result<Self, String> {
        let mut segments = Vec::new();
        let mut variables = Vec::new();
        let mut rest = command;
        // A $ without a bracket is just text
        while let Some((segment, variable)) = rest.split_once("$(") {
            let (variable, after) = variable.split_once(')').ok_or("the command ended with an open variable")?;
            segments.push(segment.to_string());
            variables.push(variable.to_string());
            rest = after;
        }
        if variables.is_empty() {
            return Err("there are no variables in the command template".to_string());
        }
        segments.push(rest.to_string());
        Ok(Self { segments, variables })
    }

    /// The command with the inputs and without the slash
    pub(super) fn command(&self, inputs: &ParsedInputs) -> String {
        let mut command = String::new();
        for (index, segment) in self.segments.iter().enumerate() {
            command.push_str(segment);
            if let Some(variable) = self.variables.get(index) {
                command.push_str(&inputs.substitution(variable));
            }
        }
        command.strip_prefix('/').map(str::to_string).unwrap_or(command)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(template: &str) -> Result<String, String> {
        Ok(CommandTemplate::parse(template)?.command(&ParsedInputs::default()))
    }

    #[test]
    fn templates_are_split_at_their_variables() {
        let template = CommandTemplate::parse("/say $5 for $(name), ü$(age)").unwrap();
        assert_eq!(template.segments, ["/say $5 for ", ", ü", ""]);
        assert_eq!(template.variables, ["name", "age"]);
    }

    #[test]
    fn inputs_that_do_not_exist_are_empty() {
        assert_eq!(run("/give $(player) stone").unwrap(), "give  stone");
    }

    #[test]
    fn templates_without_a_complete_variable_are_invalid() {
        assert!(run("/say hi").is_err());
        assert!(run("/say $(name").is_err());
    }
}
