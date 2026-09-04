//! Dialog actions
//!
//! Ported from: org/geysermc/geyser/session/dialog/action/DialogAction.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/dialog/action/DialogAction.java
//!
//! Defines actions that can be executed when a dialog button is clicked.

use std::collections::HashMap;

use crate::session::GeyserSession;
use crate::util::MinecraftKey;
use super::input::ParsedInputs;

/// A dialog action that can be executed when a button is clicked
#[derive(Debug, Clone)]
pub enum DialogAction {
    /// Open a URL in the browser
    OpenUrl(OpenUrl),
    /// Run a command
    RunCommand(RunCommand),
    /// Show another dialog
    ShowDialog(ShowDialog),
    /// Custom action sent to the server
    Custom(Custom),
    /// Dynamic command with variable substitution
    DynamicRunCommand(DynamicRunCommand),
    /// Dynamic custom action with inputs
    DynamicCustom(DynamicCustom),
}

impl DialogAction {
    /// Read a dialog action from NBT data
    pub fn read(data: &HashMap<String, serde_json::Value>) -> Option<Self> {
        let type_key = data.get("type")?.as_str()?;
        let key = MinecraftKey::parse(type_key);

        match key.path() {
            "open_url" => {
                let url = data.get("url")?.as_str()?.to_string();
                Some(DialogAction::OpenUrl(OpenUrl { url }))
            }
            "run_command" => {
                let command = data.get("command")?.as_str()?.to_string();
                Some(DialogAction::RunCommand(RunCommand { command }))
            }
            "show_dialog" => {
                // Dialog can be a string (registry key) or inline NBT
                let dialog = data.get("dialog")?;
                Some(DialogAction::ShowDialog(ShowDialog::from_value(dialog)))
            }
            "custom" => {
                let id = MinecraftKey::parse(data.get("id")?.as_str()?);
                let payload = data.get("payload").cloned();
                Some(DialogAction::Custom(Custom { id, payload }))
            }
            "dynamic/run_command" => {
                let template = data.get("template")?.as_str()?;
                Some(DialogAction::DynamicRunCommand(DynamicRunCommand::parse(template)))
            }
            "dynamic/custom" => {
                let id = MinecraftKey::parse(data.get("id")?.as_str()?);
                let additions = data.get("additions").cloned().unwrap_or(serde_json::Value::Object(Default::default()));
                Some(DialogAction::DynamicCustom(DynamicCustom { id, additions }))
            }
            _ => None,
        }
    }

    /// Run the action
    pub fn run(&self, session: &GeyserSession, inputs: &ParsedInputs) {
        match self {
            DialogAction::OpenUrl(_) => {
                // Handled specially by DialogHolder to show a form
            }
            DialogAction::RunCommand(_) | DialogAction::DynamicRunCommand(_) => {
                // Handled specially by DialogHolder for command confirmation
            }
            DialogAction::ShowDialog(show) => {
                show.run(session);
            }
            DialogAction::Custom(custom) => {
                custom.run(session);
            }
            DialogAction::DynamicCustom(dynamic) => {
                dynamic.run(session, inputs);
            }
        }
    }

    /// Check if this is a ShowDialog action
    pub fn is_show_dialog(&self) -> bool {
        matches!(self, DialogAction::ShowDialog(_))
    }
}

/// Trait for actions that run commands
pub trait CommandAction {
    /// Get the command to run
    fn command(&self, session: &GeyserSession, inputs: &ParsedInputs) -> String;

    /// Get the command without the leading slash
    fn trimmed_command(&self, session: &GeyserSession, inputs: &ParsedInputs) -> String {
        let cmd = self.command(session, inputs);
        if cmd.starts_with('/') {
            cmd[1..].to_string()
        } else {
            cmd
        }
    }
}

/// Open a URL action
#[derive(Debug, Clone)]
pub struct OpenUrl {
    pub url: String,
}

/// Run a command action
#[derive(Debug, Clone)]
pub struct RunCommand {
    pub command: String,
}

impl CommandAction for RunCommand {
    /// Returns the static command string.
    ///
    /// The session and inputs parameters are intentionally unused - RunCommand
    /// returns a fixed command string without substitution. DynamicRunCommand
    /// uses inputs for variable substitution.
    fn command(&self, _: &GeyserSession, _: &ParsedInputs) -> String {
        self.command.clone()
    }
}

/// Show another dialog action
#[derive(Debug, Clone)]
pub struct ShowDialog {
    /// The dialog to show (key reference or inline)
    pub dialog_key: Option<MinecraftKey>,
    /// Inline dialog data (if not using key reference)
    pub inline_dialog: Option<serde_json::Value>,
}

impl ShowDialog {
    /// Create from a JSON value (can be string key or inline object)
    pub fn from_value(value: &serde_json::Value) -> Self {
        if let Some(key_str) = value.as_str() {
            Self {
                dialog_key: Some(MinecraftKey::parse(key_str)),
                inline_dialog: None,
            }
        } else {
            Self {
                dialog_key: None,
                inline_dialog: Some(value.clone()),
            }
        }
    }

    /// Run the show dialog action
    pub fn run(&self, session: &GeyserSession) {
        if let Some(key) = &self.dialog_key {
            session.dialog_manager().open_dialog_by_key(&key.to_string());
        } else if let Some(inline) = &self.inline_dialog {
            // Dialog.getDialogFromHolder() parses inline NBT dialog data.
            // Java uses Holder<NbtMap> which is either a registry ID or inline NBT map.
            // The NBT contains dialog structure (title, body, buttons, inputs, etc.)
            // Requires: Dialog parsing from NBT, DialogManager.openDialog(Dialog)
            let _ = inline;
            log_inline_dialog_unsupported();
        }
    }
}

pub(crate) fn log_inline_dialog_unsupported() {
    tracing::warn!("Inline dialog not yet supported (content=redacted)");
}

/// Custom action sent to the server
#[derive(Debug, Clone)]
pub struct Custom {
    pub id: MinecraftKey,
    pub payload: Option<serde_json::Value>,
}

impl Custom {
    /// Run the custom action
    pub fn run(&self, session: &GeyserSession) {
        // Serialize payload to NBT bytes if present
        let payload_bytes = self.payload.as_ref().and_then(|p| {
            serde_json::to_vec(p).ok()
        });

        session.send_custom_click_action(&self.id.to_string(), payload_bytes);
    }
}

/// Dynamic command with variable substitution
#[derive(Debug, Clone)]
pub struct DynamicRunCommand {
    /// Template segments between variables
    pub segments: Vec<String>,
    /// Variable names to substitute
    pub variables: Vec<String>,
}

impl DynamicRunCommand {
    /// Parse a command template with $(variable) syntax
    pub fn parse(template: &str) -> Self {
        let mut segments = Vec::new();
        let mut variables = Vec::new();

        let mut last_end = 0;
        let mut pos = 0;
        let chars: Vec<char> = template.chars().collect();

        while pos < chars.len() {
            if chars[pos] == '$' && pos + 1 < chars.len() && chars[pos + 1] == '(' {
                // Found start of variable
                segments.push(template[last_end..pos].to_string());

                // Find closing paren
                let var_start = pos + 2;
                let mut var_end = var_start;
                while var_end < chars.len() && chars[var_end] != ')' {
                    var_end += 1;
                }

                if var_end < chars.len() {
                    let var_name: String = chars[var_start..var_end].iter().collect();
                    variables.push(var_name);
                    last_end = var_end + 1;
                    pos = var_end + 1;
                } else {
                    pos += 1;
                }
            } else {
                pos += 1;
            }
        }

        // Append remaining segment
        if last_end < template.len() {
            segments.push(template[last_end..].to_string());
        }

        Self { segments, variables }
    }
}

impl CommandAction for DynamicRunCommand {
    /// Builds the command by substituting template variables with input values.
    ///
    /// The session parameter is intentionally unused - DynamicRunCommand only
    /// needs inputs for variable substitution, not session state.
    fn command(&self, _: &GeyserSession, inputs: &ParsedInputs) -> String {
        let mut result = String::new();

        for (i, var) in self.variables.iter().enumerate() {
            if i < self.segments.len() {
                result.push_str(&self.segments[i]);
            }
            result.push_str(&inputs.get_substitution(var));
        }

        // Append remaining segment if any
        if self.segments.len() > self.variables.len() {
            result.push_str(&self.segments[self.segments.len() - 1]);
        }

        result
    }
}

/// Dynamic custom action with inputs
#[derive(Debug, Clone)]
pub struct DynamicCustom {
    pub id: MinecraftKey,
    pub additions: serde_json::Value,
}

impl DynamicCustom {
    /// Run the dynamic custom action
    pub fn run(&self, session: &GeyserSession, inputs: &ParsedInputs) {
        // Merge inputs with additions and send to server
        let mut payload = inputs.as_map();
        if let Some(obj) = self.additions.as_object() {
            for (k, v) in obj {
                payload.insert(k.clone(), v.clone());
            }
        }

        // Serialize merged payload to NBT bytes
        let merged_value = serde_json::Value::Object(payload.into_iter().collect());
        let payload_bytes = serde_json::to_vec(&merged_value).ok();

        session.send_custom_click_action(&self.id.to_string(), payload_bytes);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dynamic_run_command_parse() {
        let cmd = DynamicRunCommand::parse("/say hello $(name), you are $(age) years old!");
        assert_eq!(cmd.segments.len(), 3);
        assert_eq!(cmd.variables.len(), 2);
        assert_eq!(cmd.segments[0], "/say hello ");
        assert_eq!(cmd.variables[0], "name");
        assert_eq!(cmd.segments[1], ", you are ");
        assert_eq!(cmd.variables[1], "age");
        assert_eq!(cmd.segments[2], " years old!");
    }

    #[test]
    fn test_dynamic_run_command_simple() {
        let cmd = DynamicRunCommand::parse("/give $(player) diamond");
        assert_eq!(cmd.segments.len(), 2);
        assert_eq!(cmd.variables.len(), 1);
        assert_eq!(cmd.segments[0], "/give ");
        assert_eq!(cmd.variables[0], "player");
        assert_eq!(cmd.segments[1], " diamond");
    }
}
