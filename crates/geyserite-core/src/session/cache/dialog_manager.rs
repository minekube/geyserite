//! Dialog manager for server-side dialogs
//!
//! Ported from: org/geysermc/geyser/session/dialog/DialogManager.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/dialog/DialogManager.java
//!
//! Manages the currently open dialog from the Java server.

use std::collections::HashMap;

/// Dialog data from the server
#[derive(Debug, Clone)]
pub struct Dialog {
    /// Dialog type/ID (resource location key)
    pub dialog_type: String,
    /// Dialog title
    pub title: Option<String>,
    /// Dialog body text
    pub body: Option<String>,
    /// Dialog options/buttons
    pub options: Vec<DialogOption>,
}

/// A dialog option/button
#[derive(Debug, Clone)]
pub struct DialogOption {
    /// Option text
    pub text: String,
    /// Option ID
    pub id: String,
}

/// Manages the currently open dialog
///
/// Based on Java's DialogManager which tracks the open dialog
/// and provides methods to open/close dialogs.
pub struct DialogManager {
    /// Currently open dialog (if any)
    open: Option<Dialog>,
}

impl DialogManager {
    /// Create a new dialog manager
    pub fn new() -> Self {
        Self { open: None }
    }

    /// Open a new dialog
    ///
    /// If a dialog was already open, it will be closed first.
    /// This matches Java behavior where opening a new dialog
    /// replaces the previous one without running closing actions.
    pub fn open_dialog(&mut self, dialog: Dialog) {
        tracing::debug!(
            "Opening dialog: {} (title: {:?})",
            dialog.dialog_type,
            dialog.title
        );
        self.open = Some(dialog);
        // TODO: Close any existing Bedrock form
        // TODO: Send the appropriate form to the Bedrock client
    }

    /// Close the currently open dialog
    ///
    /// The dialog's closing action will not be executed.
    pub fn close(&mut self) {
        if self.open.is_some() {
            tracing::debug!("Closing dialog");
            self.open = None;
            // TODO: Close the Bedrock form if still open
        }
    }

    /// Get the currently open dialog
    pub fn current(&self) -> Option<&Dialog> {
        self.open.as_ref()
    }

    /// Check if a dialog is currently open
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// Tick the dialog manager (for animations, timeouts, etc.)
    ///
    /// Currently a no-op. Dialogs in Geyser don't need active ticking -
    /// they respond to user input via form responses.
    pub fn tick(&mut self) {
        // No-op: dialogs are event-driven, not tick-driven
    }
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
    fn test_dialog_manager() {
        let mut manager = DialogManager::new();

        assert!(!manager.is_open());

        manager.open_dialog(Dialog {
            dialog_type: "test".to_string(),
            title: Some("Test Dialog".to_string()),
            body: Some("Body text".to_string()),
            options: vec![DialogOption {
                text: "OK".to_string(),
                id: "ok".to_string(),
            }],
        });

        assert!(manager.is_open());
        assert_eq!(manager.current().unwrap().dialog_type, "test");

        manager.close();
        assert!(!manager.is_open());
    }
}
