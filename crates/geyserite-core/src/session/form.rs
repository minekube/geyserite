//! How a player gets a form, see [`geyserite_api::Form`]

use std::sync::Arc;

use geyserite_protocol_java::ProtocolState;

pub use geyserite_api::FormValues;

use crate::session::GeyserSession;
use crate::util::inventory_utils;

/// The handlers of Geyser itself get the session.
pub type Form = geyserite_api::FormFor<Arc<GeyserSession>>;

impl GeyserSession {
    /// Shows a form to the player, which closes everything else that is open
    ///
    /// Ported from: `GeyserSession.sendForm`
    pub fn send_form(&self, form: Form) {
        if self.java_state() == Some(ProtocolState::Configuration) {
            self.prepare_for_configuration_form();
        }
        // This doesn't run the action that a dialog has for being closed
        self.dialog_manager().close(self);
        self.send_dialog_form(form);
    }

    /// Shows a form without closing the open dialog, which is only for dialogs
    pub fn send_dialog_form(&self, form: Form) {
        self.close_form();
        self.form_cache().add_form(form);
        if self.is_closed() {
            return self.forget_handlers();
        }

        // The form would not show up behind an inventory
        if let Some(holder) = self.current_inventory() {
            inventory_utils::send_java_container_close(self, &holder);
            inventory_utils::close_inventory(self, Some(&holder), true);
        }
        // The client is too busy for a form until it confirmed that the inventory is closed. The
        // form is sent then.
        if !self.is_closing_inventory() && self.is_upstream_initialized() {
            self.form_cache().resend_all_forms(self);
        }
    }

    pub fn close_form(&self) {
        self.form_cache().close_forms(self);
    }

    pub fn has_form_open(&self) -> bool {
        self.form_cache().has_form_open()
    }

    /// Puts a player who isn't on the server yet into a world, a form can't be shown without one
    pub fn prepare_for_configuration_form(&self) {
        if !self.sent_spawn_packet() {
            self.connect();
        }
        // The time stands still until the server sends the right one
        self.world_cache().reset_time_parameters(self);
    }
}

#[cfg(test)]
mod tests {
    use bedrock_protocol_rs::packet::ModalFormRequestPacket;

    use super::*;

    #[tokio::test]
    async fn a_form_waits_until_the_client_can_show_it() {
        let session = GeyserSession::shared_for_test().await;
        session.set_upstream_initialized(false);
        session.send_form(Form::simple("first"));
        assert!(session.has_form_open());
        assert!(session.take_sent::<ModalFormRequestPacket>().is_empty());

        session.set_upstream_initialized(true);
        session.set_closing_inventory(true);
        session.send_form(Form::simple("second"));
        assert!(session.take_sent::<ModalFormRequestPacket>().is_empty());

        session.set_closing_inventory(false);
        session.send_form(Form::simple("third"));
        let sent = session.take_sent::<ModalFormRequestPacket>();
        assert_eq!(sent.len(), 1);
        assert!(sent[0].form_data.contains("third"));
    }
}
