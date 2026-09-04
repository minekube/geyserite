//! Dialog manager
//!
//! Ported from: org/geysermc/geyser/session/dialog/DialogManager.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/dialog/DialogManager.java
//!
//! Manages the currently open dialog for a session.

use std::sync::Arc;

use super::dialog::Dialog;
use super::holder::DialogHolder;
use crate::session::GeyserSession;

/// Manages the currently open dialog for a session
///
/// Based on Java's DialogManager which tracks the open dialog
/// and provides methods to open/close dialogs.
pub struct DialogManager {
    /// Weak reference to the session (to avoid circular reference)
    session: Option<Arc<GeyserSession>>,
    /// Currently open dialog holder
    open: Option<DialogHolder>,
}

impl DialogManager {
    /// Create a new dialog manager
    pub fn new() -> Self {
        Self {
            session: None,
            open: None,
        }
    }

    /// Set the session reference
    ///
    /// Must be called after the session is created since we can't
    /// have circular Arc references during construction.
    pub fn set_session(&mut self, session: Arc<GeyserSession>) {
        self.session = Some(session);
    }

    /// Open a dialog by registry key
    ///
    /// Looks up the dialog in the JavaRegistries.DIALOG registry and opens it.
    /// Based on Java's: `Dialog.getDialogFromKey(session, key)`
    ///
    /// Requires porting JavaRegistries.DIALOG registry first. Currently a stub.
    pub fn open_dialog_by_key(&mut self, key: &str) {
        // JavaRegistries.DIALOG registry holds registered dialog definitions.
        // Dialog.getDialogFromKey() looks up the registry entry and creates
        // a Dialog instance for the session.
        log_unavailable_dialog_key(key.len());
    }

    /// Open a new dialog
    ///
    /// If a dialog was already open, it will be closed first.
    /// The closing action of the old dialog will NOT be executed.
    /// This matches Java behavior.
    pub fn open_dialog(&mut self, dialog: Dialog) {
        if let Some(session) = &self.session {
            log_opening_dialog(dialog.dialog_type, dialog.title.len());

            // Close any existing form without running close action
            session.close_form();

            // Create new holder
            let holder = DialogHolder::new(session.clone(), dialog);

            // Store and send the form
            self.open = Some(holder);

            // Send the form to the client
            if let Some(holder) = &self.open {
                self.send_dialog_form(holder);
            }
        }
    }

    /// Send the dialog as a Bedrock form
    fn send_dialog_form(&self, holder: &DialogHolder) {
        let dialog = holder.dialog();

        if dialog.has_inputs() {
            // Send as CustomForm
            self.send_custom_form(holder);
        } else {
            // Send as SimpleForm
            self.send_simple_form(holder);
        }
    }

    /// Send a CustomForm for dialogs with inputs
    fn send_custom_form(&self, holder: &DialogHolder) {
        let dialog = holder.dialog();

        // Build form elements
        let mut elements = Vec::new();

        // Add body labels
        for label in &dialog.labels {
            elements.push(crate::session::CustomFormElement::label(label.clone()));
        }

        // Add inputs
        for input in &dialog.inputs {
            match &input.input_type {
                super::input::DialogInputType::Boolean(b) => {
                    elements.push(crate::session::CustomFormElement::toggle(
                        b.label.clone(),
                        b.initial,
                    ));
                }
                super::input::DialogInputType::Text(t) => {
                    let label = if t.label_visible { &t.label } else { "" };
                    elements.push(crate::session::CustomFormElement::input(
                        label.to_string(),
                        String::new(),
                        t.initial.clone(),
                    ));
                }
                super::input::DialogInputType::NumberRange(n) => {
                    elements.push(crate::session::CustomFormElement::Slider {
                        text: n.label.clone(),
                        min: n.min as f32,
                        max: n.max as f32,
                        step: n.width.step() as f32,
                        default: n.initial as f32,
                    });
                }
                super::input::DialogInputType::SingleOption(s) => {
                    let options: Vec<String> = s.options.iter()
                        .map(|o| o.display.clone())
                        .collect();
                    elements.push(crate::session::CustomFormElement::Dropdown {
                        text: s.label.clone(),
                        options,
                        default: s.initial as usize,
                    });
                }
            }
        }

        // Send the form
        if let Some(session) = &self.session {
            session.send_dialog_custom_form(&dialog.title, &elements);
        }
    }

    /// Send a SimpleForm for dialogs without inputs
    fn send_simple_form(&self, holder: &DialogHolder) {
        let dialog = holder.dialog();

        // Build form buttons
        let buttons: Vec<crate::session::FormButton> = dialog.buttons.iter()
            .map(|b| crate::session::FormButton {
                text: b.label.clone(),
                image: None,
            })
            .collect();

        // Send the form
        if let Some(session) = &self.session {
            session.send_dialog_simple_form(&dialog.title, &dialog.body_text(), &buttons);
        }
    }

    /// Close the currently open dialog
    ///
    /// The dialog's closing action will NOT be executed. Returns whether a dialog was closed;
    /// [`GeyserSession::close_dialog`](crate::session::GeyserSession::close_dialog) uses this to
    /// close the associated Bedrock form after releasing the manager lock.
    pub fn close(&mut self) -> bool {
        if let Some(mut holder) = self.open.take() {
            tracing::debug!("Closing dialog");
            holder.invalidate();
            return true;
        }
        false
    }

    /// Get the currently open dialog holder
    pub fn open(&self) -> Option<&DialogHolder> {
        self.open.as_ref()
    }

    /// Get a mutable reference to the currently open dialog holder
    pub fn open_mut(&mut self) -> Option<&mut DialogHolder> {
        self.open.as_mut()
    }

    /// Check if a dialog is currently open
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// Tick the dialog manager
    ///
    /// Updates the dialog holder (for wait timeouts, etc.)
    pub fn tick(&mut self) {
        if let Some(holder) = &mut self.open {
            holder.tick();
        }
    }
}

pub(crate) fn log_unavailable_dialog_key(key_len: usize) {
    tracing::warn!("Dialog registry not yet implemented (key_len={key_len}, content=redacted)");
}

pub(crate) fn log_opening_dialog(dialog_type: impl std::fmt::Debug, title_len: usize) {
    tracing::debug!("Opening dialog type={dialog_type:?} title_len={title_len}");
}

impl Default for DialogManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dialog_manager_creation() {
        let manager = DialogManager::new();
        assert!(!manager.is_open());
    }

    #[test]
    fn test_dialog_manager_open_without_session() {
        let mut manager = DialogManager::new();
        let dialog = Dialog::default();

        // Should not panic even without session
        manager.open_dialog(dialog);

        // Dialog won't be opened without session
        assert!(!manager.is_open());
    }
}
