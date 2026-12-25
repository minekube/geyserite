//! The open dialog of a player
//!
//! Ported from: org/geysermc/geyser/session/dialog/DialogManager.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/dialog/DialogManager.java

use std::sync::Arc;

use parking_lot::Mutex;

use super::dialog::{Dialog, DialogReference};
use super::holder::DialogHolder;
use crate::session::GeyserSession;

/// The lock is never held while a form is sent or closed: their handlers use the manager too.
#[derive(Default)]
pub struct DialogManager {
    open: Mutex<Option<Arc<DialogHolder>>>,
}

impl DialogManager {
    pub fn open(&self) -> Option<Arc<DialogHolder>> {
        self.open.lock().clone()
    }

    pub fn open_reference(&self, session: &GeyserSession, dialog: &DialogReference) {
        match dialog.resolve(session) {
            Ok(dialog) => self.open_dialog(session, dialog),
            // The reason never has the texts of the dialog
            Err(error) => tracing::warn!("Can not open a dialog: {error}"),
        }
    }

    /// Opens a dialog. One that is already open is closed without its closing action, like on Java.
    pub fn open_dialog(&self, session: &GeyserSession, dialog: Dialog) {
        let holder = Arc::new(DialogHolder::new(dialog));
        *self.open.lock() = Some(holder.clone());
        session.close_form();
        holder.dialog().send_form(session, &holder, None);
    }

    pub fn tick(&self, session: &GeyserSession) {
        if let Some(open) = self.open() {
            open.tick(session);
        }
    }

    /// Closes the open dialog without its closing action.
    pub fn close(&self, session: &GeyserSession) {
        let was_open = self.open.lock().take().is_some();
        if was_open {
            session.close_form();
        }
    }
}
