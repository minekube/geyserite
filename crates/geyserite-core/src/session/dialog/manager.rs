//! The dialog that a player has open
//!
//! Ported from: org/geysermc/geyser/session/dialog/DialogManager.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/dialog/DialogManager.java

use std::sync::Arc;

use geyserite_protocol_java::packets::clientbound::DialogHolder as Holder;
use parking_lot::Mutex;

use crate::session::GeyserSession;
use crate::text::brief;

use super::dialog::Dialog;
use super::holder::DialogHolder;

#[derive(Default)]
pub struct DialogManager {
    open: Mutex<Option<Arc<DialogHolder>>>,
}

impl DialogManager {
    /// Opens a dialog. One that was open before closes without running what it does when it is closed.
    pub fn open_dialog(&self, session: &GeyserSession, dialog: Arc<Dialog>) {
        let holder = Arc::new(DialogHolder::new(dialog));
        *self.open.lock() = Some(holder.clone());
        session.close_form();
        holder.send_form(session);
    }

    /// Opens a dialog by its key in the registry of the server
    pub fn open_by_key(&self, session: &GeyserSession, key: &str) {
        let dialog = Dialog::from_key(&session.java_registries(), key);
        self.open_read(session, dialog);
    }

    /// Opens a dialog that the server sent or that is in its registry
    pub fn open_holder(&self, session: &GeyserSession, dialog: &Holder) {
        let dialog = Dialog::from_holder(&session.java_registries(), dialog);
        self.open_read(session, dialog);
    }

    fn open_read(&self, session: &GeyserSession, dialog: Result<Arc<Dialog>, String>) {
        match dialog {
            Ok(dialog) => self.open_dialog(session, dialog),
            Err(error) => tracing::error!("Unable to open a dialog of the server: {}", brief(error)),
        }
    }

    pub fn tick(&self, session: &GeyserSession) {
        let open = self.open.lock().clone();
        if let Some(open) = open {
            open.tick(session);
        }
    }

    pub fn is_open(&self, holder: &Arc<DialogHolder>) -> bool {
        self.open.lock().as_ref().is_some_and(|open| Arc::ptr_eq(open, holder))
    }

    pub fn close(&self, session: &GeyserSession) {
        let open = self.open.lock().take();
        if open.is_some() {
            // The form may be closed already. This doesn't run what the dialog does when it is
            // closed, because it doesn't count as open anymore.
            session.close_form();
        }
    }
}
