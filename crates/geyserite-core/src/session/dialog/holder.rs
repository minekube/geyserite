//! Dialog holder - manages an open dialog
//!
//! Ported from: org/geysermc/geyser/session/dialog/DialogHolder.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/dialog/DialogHolder.java
//!
//! Manages an open dialog, handling input, button presses, and after actions.

use std::sync::Arc;
use std::time::Instant;

use parking_lot::RwLock;

use super::action::{CommandAction, DialogAction};
use super::button::DialogButton;
use super::dialog::{AfterAction, Dialog, DialogType};
use super::input::ParsedInputs;
use crate::session::{FormButton, GeyserSession};

/// Manages an open dialog
///
/// This struct tracks the state of an open dialog and handles:
/// - Executing button actions with proper after-action behavior
/// - Remembering form inputs for restoration
/// - Command confirmation dialogs
/// - "Wait for response" screens
pub struct DialogHolder {
    /// Reference to the session
    session: Arc<GeyserSession>,
    /// The dialog being managed
    dialog: Dialog,
    /// Time when "wait for response" screen was sent
    response_wait_time: Option<Instant>,
    /// Whether to show the "back" button on wait screen
    send_back_button: bool,
    /// Whether the dialog should close after next action
    should_close: bool,
    /// Last inputs entered by the user
    last_inputs: RwLock<Option<ParsedInputs>>,
    /// Whether this holder is still valid (the dialog is still open)
    is_valid: bool,
}

impl DialogHolder {
    /// Create a new dialog holder
    pub fn new(session: Arc<GeyserSession>, dialog: Dialog) -> Self {
        Self {
            session,
            dialog,
            response_wait_time: None,
            send_back_button: false,
            should_close: false,
            last_inputs: RwLock::new(None),
            is_valid: true,
        }
    }

    /// Get the session
    pub fn session(&self) -> &GeyserSession {
        &self.session
    }

    /// Get the dialog
    pub fn dialog(&self) -> &Dialog {
        &self.dialog
    }

    /// Check if this holder is still valid
    pub fn is_valid(&self) -> bool {
        self.is_valid
    }

    /// Invalidate this holder
    pub fn invalidate(&mut self) {
        self.is_valid = false;
    }

    /// Run a button action with the given inputs
    ///
    /// This method handles:
    /// - Command confirmation for restricted/unknown commands
    /// - URL display forms
    /// - Dialog opening
    /// - After action behavior (close, none, wait_for_response)
    pub fn run_button(&mut self, button: Option<&DialogButton>, inputs: ParsedInputs) {
        *self.last_inputs.write() = Some(inputs.clone());

        if !self.is_valid {
            return;
        }

        if self.run_action(button, &inputs) {
            self.run_after_action();
        }
    }

    /// Close the dialog (called when ESC is pressed or X is clicked)
    pub fn close_dialog(&mut self, on_cancel: Option<&DialogButton>) {
        if !self.is_valid {
            return;
        }

        if self.dialog.can_close_with_escape {
            self.should_close = true;
            let inputs = self.last_inputs.read().clone()
                .unwrap_or_else(|| self.dialog.default_inputs.clone());

            if self.run_action(on_cancel, &inputs) {
                self.session.close_dialog();
            }
        } else {
            // Dialog cannot be closed with ESC, reopen it
            self.reopen_dialog();
        }
    }

    /// Tick the dialog holder
    ///
    /// Checks if "wait for response" timeout has been reached
    pub fn tick(&mut self) {
        if let Some(wait_time) = self.response_wait_time {
            if !self.send_back_button && wait_time.elapsed().as_secs() > 5 {
                self.send_back_button = true;
                self.session.close_form();
                // Form will be reopened with back button
            }
        }
    }

    /// Run the dialog's after action
    fn run_after_action(&mut self) {
        let inputs = self.last_inputs.read().clone()
            .unwrap_or_else(|| self.dialog.default_inputs.clone());

        match self.dialog.after_action {
            AfterAction::None => {
                // Keep dialog open with current inputs
                self.restore_form(&inputs);
            }
            AfterAction::Close => {
                // Close the dialog
                self.session.close_dialog();
            }
            AfterAction::WaitForResponse => {
                // Show "waiting for response" screen
                self.response_wait_time = Some(Instant::now());
                self.send_back_button = false;
                self.wait_for_response();
            }
        }
    }

    /// Run a button action
    ///
    /// Returns true if the after action should be run, false if not
    /// (e.g., when a confirmation form was shown)
    fn run_action(&mut self, button: Option<&DialogButton>, inputs: &ParsedInputs) -> bool {
        let action = button.and_then(|b| b.action.as_ref());

        if let Some(action) = action {
            match action {
                DialogAction::RunCommand(cmd) => {
                    let command = cmd.trimmed_command(&self.session, inputs);
                    self.handle_command(&command, inputs);
                    false
                }
                DialogAction::DynamicRunCommand(cmd) => {
                    let command = cmd.trimmed_command(&self.session, inputs);
                    self.handle_command(&command, inputs);
                    false
                }
                DialogAction::OpenUrl(url) => {
                    self.show_url(&url.url);
                    false
                }
                DialogAction::ShowDialog(_) => {
                    action.run(&self.session, inputs);
                    false
                }
                _ => {
                    action.run(&self.session, inputs);
                    true
                }
            }
        } else {
            true
        }
    }

    /// Handle a command action
    fn handle_command(&mut self, command: &str, _: &ParsedInputs) {
        let root = command.split_whitespace().next().unwrap_or("").to_string();

        // Check if command requires confirmation
        let restricted = self.session.restricted_commands().contains(&root);
        let known = self.session.known_commands().contains(&root);

        if restricted {
            self.show_command_confirmation(command, false);
        } else if !known {
            self.show_command_confirmation(command, true);
        } else {
            self.session.send_command(command);
        }
    }

    /// Show command confirmation form
    fn show_command_confirmation(&mut self, command: &str, unknown: bool) {
        let title = "Confirm Command";
        let content = if unknown {
            format!("This command may have errors:\n§e{}§r\n\nAre you sure you want to run it?", command)
        } else {
            format!("This command requires operator permissions:\n§e{}§r\n\nAre you sure you want to run it?", command)
        };

        // Use a modal form for yes/no confirmation
        self.session.send_dialog_modal_form(
            &title,
            &content,
            "gui.yes",
            "gui.no",
        );

        // Note: The actual response handling happens in modal_form_response.rs
        // The command execution is handled there, not stored here
        log_command_confirmation(command.len(), unknown);
    }

    /// Show URL form
    fn show_url(&mut self, url: &str) {
        // Show a simple form with the URL
        // Bedrock can't open URLs directly, so we show them to the user
        let title = "Open URL";
        let content = format!("The server wants to open this URL:\n\n§b{}§r\n\nCopy the URL and open it in your browser.", url);

        let buttons = vec![
            FormButton::new("Close"),
        ];

        self.session
            .send_dialog_simple_form(&title, &content, &buttons);
        log_url_form(url.len());
    }

    /// Show "waiting for response" form
    fn wait_for_response(&self) {
        let title = "Waiting for Response";
        let content = if self.send_back_button {
            "The server is taking a while to respond.\nYou can go back to the previous dialog."
        } else {
            "Waiting for server response..."
        };

        let buttons = if self.send_back_button {
            vec![FormButton::new("Back")]
        } else {
            vec![]
        };

        self.session
            .send_dialog_simple_form(&title, content, &buttons);
        tracing::debug!("Showing wait for response form (back button: {})", self.send_back_button);
    }

    /// Reopen the dialog with last inputs
    fn reopen_dialog(&self) {
        if !self.is_valid {
            return;
        }

        let inputs = self.last_inputs.read().clone();
        if let Some(inputs) = inputs {
            self.restore_form(&inputs);
        } else {
            self.send_form();
        }
    }

    /// Send the dialog form to the client
    fn send_form(&self) {
        self.build_and_send_form(None);
    }

    /// Restore the dialog form with the given inputs
    fn restore_form(&self, inputs: &ParsedInputs) {
        self.build_and_send_form(Some(inputs));
    }

    /// Build and send the Bedrock form based on dialog type
    fn build_and_send_form(&self, _: Option<&ParsedInputs>) {
        let title = self.dialog.form_title();
        let content = self.dialog.body_text();

        // Build buttons from dialog
        let buttons: Vec<FormButton> = self.dialog.buttons.iter()
            .map(|b| FormButton::new(&b.label))
            .collect();

        match self.dialog.dialog_type {
            DialogType::Notice => {
                // Simple form with just content and optional buttons
                self.session
                    .send_dialog_simple_form(title, &content, &buttons);
            }
            DialogType::Confirmation => {
                // Modal form with two buttons (yes/no style)
                let button1 = buttons.get(0).map(|b| b.text.as_str()).unwrap_or("Yes");
                let button2 = buttons.get(1).map(|b| b.text.as_str()).unwrap_or("No");
                self.session
                    .send_dialog_modal_form(title, &content, button1, button2);
            }
            DialogType::MultiAction | DialogType::ServerLinks | DialogType::DialogList => {
                // Simple form with multiple buttons
                self.session
                    .send_dialog_simple_form(title, &content, &buttons);
            }
        }

        log_dialog_form(title.len(), self.dialog.dialog_type, buttons.len());
    }
}

/// A substituted command may contain form input or credentials; log its shape only.
pub(crate) fn log_command_confirmation(command_len: usize, unknown: bool) {
    tracing::debug!(
        "Showing command confirmation (command_len={command_len}, unknown={unknown}, content=redacted)"
    );
}

pub(crate) fn log_url_form(url_len: usize) {
    tracing::debug!("Showing URL form (url_len={url_len}, content=redacted)");
}

pub(crate) fn log_dialog_form(dialog_title_len: usize, dialog_type: DialogType, button_count: usize) {
    tracing::debug!(
        "Sent dialog form (title_len={dialog_title_len}, type={dialog_type:?}, button_count={button_count})"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dialog_holder_creation() {
        // Can't easily test without a session, but we can test the struct exists
        let dialog = Dialog::default();
        assert!(dialog.can_close_with_escape);
    }
}
