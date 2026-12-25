//! An open dialog with the forms that belong to it
//!
//! Ported from: org/geysermc/geyser/session/dialog/DialogHolder.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/dialog/DialogHolder.java
//!
//! Bedrock closes forms in many situations, also when another form is opened. So everything that is
//! done here first checks that the dialog is still the open one.

use std::sync::Arc;
use std::time::{Duration, Instant};

use nbtx::Value;
use parking_lot::Mutex;
use serde_json::json;

use super::action::DialogAction;
use super::button::DialogButton;
use super::dialog::{AfterAction, Dialog};
use super::input::ParsedInputs;
use crate::session::cache::{FormResponse, FormResponseHandler};
use crate::session::{FormButton, GeyserSession};
use crate::text::{GeyserLocale, MinecraftLocale};
use crate::translator::text::convert_component;

/// How long the server has to send another dialog before the player can leave
const RESPONSE_TIMEOUT: Duration = Duration::from_secs(5);

pub struct DialogHolder {
    dialog: Dialog,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    /// Since when the form that waits for the server is open
    waiting_since: Option<Instant>,
    /// Whether that form has a button to go back
    back_button: bool,
    /// The dialog should close as soon as the form in front of it is done.
    should_close: bool,
    /// Bedrock doesn't send the inputs when a form is closed.
    last_inputs: Option<ParsedInputs>,
}

impl DialogHolder {
    pub(super) fn new(dialog: Dialog) -> Self {
        Self { dialog, state: Mutex::default() }
    }

    pub(super) fn dialog(&self) -> &Dialog {
        &self.dialog
    }

    /// Makes the handler of a form that belongs to this dialog.
    pub(super) fn form_handler(
        self: &Arc<Self>,
        session: &GeyserSession,
        handler: impl Fn(&Arc<Self>, &GeyserSession, FormResponse) + Send + Sync + 'static,
    ) -> Option<FormResponseHandler> {
        // The session has the forms, so they only have a weak reference to it
        let session = Arc::downgrade(&session.get_arc()?);
        let holder = self.clone();
        Some(Box::new(move |response| {
            if let Some(session) = session.upgrade() {
                handler(&holder, &session, response);
            }
        }))
    }

    fn still_valid(self: &Arc<Self>, session: &GeyserSession) -> bool {
        session.dialog_manager().open().is_some_and(|open| Arc::ptr_eq(&open, self))
    }

    #[cfg(test)]
    pub(super) fn wait_since(&self, since: Instant) {
        self.state.lock().waiting_since = Some(since);
    }

    fn should_close(&self) -> bool {
        self.state.lock().should_close
    }

    pub(super) fn run_button(self: &Arc<Self>, session: &GeyserSession, button: &DialogButton, inputs: ParsedInputs) {
        self.state.lock().last_inputs = Some(inputs.clone());
        if self.still_valid(session) && self.run_action(session, Some(button), &inputs) {
            self.run_after_action(session);
        }
    }

    pub(super) fn tick(self: &Arc<Self>, session: &GeyserSession) {
        let mut state = self.state.lock();
        let timed_out = state.waiting_since.is_some_and(|since| since.elapsed() > RESPONSE_TIMEOUT);
        if timed_out && !state.back_button {
            state.back_button = true;
            drop(state);
            // Opens again with the button
            session.close_form();
        }
    }

    /// The player clicked the X of the form, which is like pressing escape on Java.
    pub(super) fn close_dialog(self: &Arc<Self>, session: &GeyserSession) {
        if !self.still_valid(session) {
            return;
        }
        if !self.dialog.can_close_with_escape {
            self.reopen_dialog(session);
            return;
        }
        let inputs = {
            let mut state = self.state.lock();
            state.should_close = true;
            state.last_inputs.clone().unwrap_or_else(|| self.dialog.default_inputs())
        };
        if self.run_action(session, self.dialog.on_cancel(), &inputs) {
            session.dialog_manager().close(session);
        }
    }

    /// Goes back to the dialog, or closes it if it should be closed.
    fn reopen_dialog(self: &Arc<Self>, session: &GeyserSession) {
        if !self.still_valid(session) {
            return;
        }
        if self.should_close() {
            session.dialog_manager().close(session);
            return;
        }
        self.state.lock().waiting_since = None;
        self.send_dialog(session);
    }

    fn send_dialog(self: &Arc<Self>, session: &GeyserSession) {
        let inputs = self.state.lock().last_inputs.clone();
        self.dialog.send_form(session, self, inputs.as_ref());
    }

    fn run_after_action(self: &Arc<Self>, session: &GeyserSession) {
        match self.dialog.after_action {
            AfterAction::None => self.send_dialog(session),
            AfterAction::Close => session.dialog_manager().close(session),
            AfterAction::WaitForResponse => {
                {
                    let mut state = self.state.lock();
                    state.waiting_since = Some(Instant::now());
                    state.back_button = false;
                }
                self.wait_for_response(session);
            }
        }
    }

    /// Closes the dialog if it should be closed, and does its after action if not.
    fn finish_action(self: &Arc<Self>, session: &GeyserSession) {
        if self.should_close() {
            session.dialog_manager().close(session);
        } else {
            self.run_after_action(session);
        }
    }

    fn wait_for_response(self: &Arc<Self>, session: &GeyserSession) {
        let locale = session.locale();
        let back_button = self.state.lock().back_button;
        let content = if back_button { "geyser.dialogs.waiting_for_a_while" } else { "geyser.dialogs.waiting_for_response" };
        let buttons = back_button.then(|| FormButton::new(MinecraftLocale::get_locale_string("gui.back", &locale)));

        session.send_dialog_simple_form(
            &MinecraftLocale::get_locale_string("gui.waitingForResponse.title", &locale),
            &GeyserLocale::get_player_locale_string(content, &locale, &[]),
            buttons.as_slice(),
            self.form_handler(session, |holder, session, response| match response {
                FormResponse::SimpleButton(_) => session.dialog_manager().close(session),
                _ if holder.still_valid(session) => holder.wait_for_response(session),
                _ => {}
            }),
        );
    }

    /// Runs the action of a button. Returns whether it is done: another dialog or a form in front of
    /// this one takes care of the rest itself.
    fn run_action(self: &Arc<Self>, session: &GeyserSession, button: Option<&DialogButton>, inputs: &ParsedInputs) -> bool {
        match button.and_then(|button| button.action.as_ref()) {
            None => {}
            Some(DialogAction::RunCommand(command)) => {
                let command = command.command(inputs);
                let root = command.split(' ').next().unwrap_or_default();
                // Only the command itself is checked, its arguments could need more permissions
                if session.is_command_restricted(root) {
                    self.show_command_confirmation(session, command, "multiplayer.confirm_command.permissions_required");
                    return false;
                }
                if !session.is_command_known(root) {
                    self.show_command_confirmation(session, command, "multiplayer.confirm_command.parse_errors");
                    return false;
                }
                session.send_command(&command);
            }
            Some(DialogAction::OpenUrl(url)) => {
                self.show_url(session, url);
                return false;
            }
            Some(DialogAction::ShowDialog(dialog)) => {
                session.dialog_manager().open_reference(session, dialog);
                return false;
            }
            Some(DialogAction::Custom { id, payload }) => {
                session.send_custom_click_action(id, Some(Value::Compound(payload.clone())));
            }
            Some(DialogAction::DynamicCustom { id, additions }) => {
                let mut payload = inputs.to_nbt();
                payload.extend(additions.clone());
                session.send_custom_click_action(id, Some(Value::Compound(payload)));
            }
        }
        true
    }

    fn show_command_confirmation(self: &Arc<Self>, session: &GeyserSession, command: String, reason: &str) {
        let locale = session.locale();
        let text = |key| MinecraftLocale::get_locale_string(key, &locale);
        let content = json!({"translate": reason, "with": [{"text": command, "color": "yellow"}]});

        session.send_dialog_modal_form(
            &text("multiplayer.confirm_command.title"),
            &convert_component(&content, &locale),
            &text("gui.yes"),
            &text("gui.no"),
            self.form_handler(session, move |holder, session, response| {
                if let FormResponse::ModalChoice(true) = response {
                    session.send_command(&command);
                    holder.finish_action(session);
                } else {
                    // Java goes back to the dialog, even if it was about to close
                    holder.state.lock().should_close = false;
                    holder.reopen_dialog(session);
                }
            }),
        );
    }

    fn show_url(self: &Arc<Self>, session: &GeyserSession, url: &str) {
        let locale = session.locale();
        let text = |key| MinecraftLocale::get_locale_string(key, &locale);
        let ask = GeyserLocale::get_player_locale_string("geyser.dialogs.open_url", &locale, &[]);
        let warning = json!({"translate": "chat.link.warning", "color": "red"});
        let content = json!({"text": format!("{ask}\n\n{url}\n\n"), "extra": [warning]});

        session.send_dialog_simple_form(
            &text("chat.link.open"),
            &convert_component(&content, &locale),
            &[FormButton::new(text("gui.ok"))],
            self.form_handler(session, |holder, session, _| {
                if holder.still_valid(session) {
                    holder.finish_action(session);
                }
            }),
        );
    }
}
