//! A dialog that is open and what the player does in it
//!
//! Ported from: org/geysermc/geyser/session/dialog/DialogHolder.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/dialog/DialogHolder.java

use std::sync::Arc;
use std::time::Duration;

use parking_lot::Mutex;
use serde_json::json;
use tokio::time::Instant;

use crate::session::form::{Form, FormValues};
use crate::session::GeyserSession;
use crate::text::{GeyserLocale, MinecraftLocale};
use crate::translator::text::{convert_message, TextTranslator};
use crate::translator::text_budget::TextBudget;

use super::action::{send_custom_action, DialogAction};
use super::button::DialogButton;
use super::dialog::{AfterAction, Dialog};
use super::input::ParsedInputs;

/// How long the player has to wait for the server until they can go back
const BACK_BUTTON_AFTER: Duration = Duration::from_secs(5);

pub struct DialogHolder {
    dialog: Arc<Dialog>,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    /// Since when the player waits for an answer of the server
    waiting_since: Option<Instant>,
    send_back_button: bool,
    should_close: bool,
    last_inputs: Option<ParsedInputs>,
}

impl DialogHolder {
    pub fn new(dialog: Arc<Dialog>) -> Self {
        Self { dialog, state: Mutex::default() }
    }

    fn still_valid(self: &Arc<Self>, session: &GeyserSession) -> bool {
        session.dialog_manager().is_open(self)
    }

    /// Shows the dialog with what the player filled in before
    pub fn send_form(self: &Arc<Self>, session: &GeyserSession) {
        let inputs = self.state.lock().last_inputs.clone();
        self.send_form_with(session, inputs.unwrap_or_else(|| self.dialog.default_inputs()));
    }

    fn send_form_with(self: &Arc<Self>, session: &GeyserSession, inputs: ParsedInputs) {
        TextBudget::FORM.run(|| self.convert_and_send(session, inputs));
    }

    fn convert_and_send(self: &Arc<Self>, session: &GeyserSession, inputs: ParsedInputs) {
        let dialog = &self.dialog;
        let buttons = dialog.buttons(session);
        let labels: Vec<_> = dialog.labels.iter().map(|label| session.convert_text(label)).collect();
        let title = session.convert_text(&dialog.title);
        let holder = self.clone();

        if dialog.inputs.is_empty() {
            let mut form = Form::simple(&title).content(&labels.join("\n\n"));
            for button in &buttons {
                form = form.button(&session.convert_text(&button.label));
            }
            session.send_dialog_form(form.on_button(move |session, clicked| match clicked {
                Some(clicked) => holder.run_button(session, &buttons[clicked], ParsedInputs::default()),
                None => holder.close_dialog(session),
            }));
            return;
        }

        let mut form = Form::custom(&title);
        for label in &labels {
            form = form.label(label);
        }
        form = inputs.add_to(form, session);
        if dialog.notice_button().is_none() {
            let labels: Vec<_> = buttons.iter().map(|button| session.convert_text(&button.label)).collect();
            let title =
                GeyserLocale::get_player_locale_string("geyser.dialogs.select_action", &session.locale(), &[]);
            form = form.dropdown(&title, &labels, 0);
        }
        session.send_dialog_form(form.on_values(move |session, values| match values {
            Some(values) => holder.read_inputs(session, &buttons, values),
            None => holder.close_dialog(session),
        }));
    }

    fn read_inputs(self: &Arc<Self>, session: &GeyserSession, buttons: &[DialogButton], mut values: FormValues) {
        let inputs = ParsedInputs::read(&self.dialog.inputs, &mut values);
        if inputs.has_errors() {
            self.send_form_with(session, inputs);
            return;
        }
        // A notice has no choice, its only button is the first one
        let clicked = if self.dialog.notice_button().is_some() { 0 } else { values.next_index() };
        if let Some(button) = buttons.get(clicked) {
            self.run_button(session, button, inputs);
        }
    }

    fn run_button(self: &Arc<Self>, session: &GeyserSession, button: &DialogButton, inputs: ParsedInputs) {
        self.state.lock().last_inputs = Some(inputs.clone());
        if self.still_valid(session) && self.run_action(session, Some(button), &inputs) {
            self.run_after_action(session);
        }
    }

    pub fn tick(self: &Arc<Self>, session: &GeyserSession) {
        {
            let mut state = self.state.lock();
            let waited = state.waiting_since.is_some_and(|since| since.elapsed() > BACK_BUTTON_AFTER);
            if !waited || state.send_back_button {
                return;
            }
            state.send_back_button = true;
        }
        // It opens again with a button to go back
        session.close_form();
    }

    /// The player clicked on the X in the corner, which counts as pressing escape. The client also
    /// does this if it can't show the form or if it opens another one.
    fn close_dialog(self: &Arc<Self>, session: &GeyserSession) {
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
            state.last_inputs.clone()
        };
        let inputs = inputs.unwrap_or_else(|| self.dialog.default_inputs());
        if self.run_action(session, self.dialog.on_cancel(), &inputs) {
            session.dialog_manager().close(session);
        }
    }

    fn reopen_dialog(self: &Arc<Self>, session: &GeyserSession) {
        if !self.still_valid(session) {
            return;
        }
        let should_close = {
            let mut state = self.state.lock();
            state.waiting_since = None;
            state.should_close
        };
        if should_close {
            session.dialog_manager().close(session);
        } else {
            self.send_form(session);
        }
    }

    /// What happens if the action of a button didn't open another dialog
    fn run_after_action(self: &Arc<Self>, session: &GeyserSession) {
        match self.dialog.after_action {
            AfterAction::None => self.send_form(session),
            AfterAction::Close => session.dialog_manager().close(session),
            AfterAction::WaitForResponse => {
                {
                    let mut state = self.state.lock();
                    state.waiting_since = Some(Instant::now());
                    state.send_back_button = false;
                }
                self.wait_for_response(session);
            }
        }
    }

    /// Closes the dialog or does what comes after the action
    fn finish(self: &Arc<Self>, session: &GeyserSession) {
        let should_close = self.state.lock().should_close;
        if should_close {
            session.dialog_manager().close(session);
        } else {
            self.run_after_action(session);
        }
    }

    fn wait_for_response(self: &Arc<Self>, session: &GeyserSession) {
        let back_button = self.state.lock().send_back_button;
        let content =
            if back_button { "geyser.dialogs.waiting_for_a_while" } else { "geyser.dialogs.waiting_for_response" };
        let locale = session.locale();
        let mut form = Form::simple("gui.waitingForResponse.title")
            .translated(MinecraftLocale::get_locale_string, &locale)
            .content(&GeyserLocale::get_player_locale_string(content, &locale, &[]));
        if back_button {
            form = form.button("gui.back");
        }
        let holder = self.clone();
        session.send_dialog_form(form.on_button(move |session, clicked| {
            if clicked.is_some() {
                session.dialog_manager().close(session);
            } else if holder.still_valid(session) {
                holder.wait_for_response(session);
            }
        }));
    }

    /// Whether the dialog is done, which it isn't if the action opened something else
    fn run_action(
        self: &Arc<Self>,
        session: &GeyserSession,
        button: Option<&DialogButton>,
        inputs: &ParsedInputs,
    ) -> bool {
        let Some(action) = button.and_then(|button| button.action.as_ref()) else {
            return true;
        };
        if let Some(command) = action.command(inputs) {
            // The player has to confirm commands that are unknown or that need the permissions of an
            // operator. The arguments could need them too, but that isn't checked.
            let root = command.split(' ').next().unwrap_or_default();
            if session.is_restricted_command(root) {
                self.show_command_confirmation(session, command, "multiplayer.confirm_command.permissions_required");
                return false;
            }
            if !session.is_known_command(root) {
                self.show_command_confirmation(session, command, "multiplayer.confirm_command.parse_errors");
                return false;
            }
            session.send_command(&command);
            return true;
        }
        match action {
            DialogAction::OpenUrl(url) => {
                self.show_url(session, url);
                return false;
            }
            DialogAction::ShowDialog(dialog) => {
                session.dialog_manager().open_dialog(session, dialog.clone());
                return false;
            }
            DialogAction::ShowUnreadDialog(dialog) => {
                session.dialog_manager().open_holder(session, dialog);
                return false;
            }
            DialogAction::Custom { id, payload } => send_custom_action(session, id, payload.clone()),
            DialogAction::DynamicCustom { id, additions } => {
                let mut payload = inputs.as_nbt_map();
                payload.extend(additions.clone());
                send_custom_action(session, id, payload);
            }
            DialogAction::RunCommand(_) | DialogAction::DynamicRunCommand(_) => {}
        }
        true
    }

    fn show_command_confirmation(self: &Arc<Self>, session: &GeyserSession, command: String, reason: &str) {
        let locale = session.locale();
        let content = json!({ "translate": reason, "with": [{ "text": command, "color": "yellow" }] });
        let form = Form::modal("multiplayer.confirm_command.title", "", "", "")
            .translated(MinecraftLocale::get_locale_string, &locale)
            .content(&convert_message(&content.to_string(), &locale))
            .buttons("gui.yes", "gui.no");
        let holder = self.clone();
        session.send_dialog_form(form.on_choice(move |session, choice| {
            if choice == Some(true) {
                session.send_command(&command);
                holder.finish(session);
            } else {
                // The player goes back to the dialog, even if it was about to close
                holder.state.lock().should_close = false;
                holder.reopen_dialog(session);
            }
        }));
    }

    fn show_url(self: &Arc<Self>, session: &GeyserSession, url: &str) {
        let locale = session.locale();
        let explanation = GeyserLocale::get_player_locale_string("geyser.dialogs.open_url", &locale, &[]);
        let content = json!({
            "text": explanation,
            "extra": ["\n\n", url, "\n\n", { "translate": "chat.link.warning", "color": "red" }],
        });
        let form = Form::simple("chat.link.open")
            .translated(MinecraftLocale::get_locale_string, &locale)
            .content(&convert_message(&content.to_string(), &locale))
            .button("gui.ok");
        let holder = self.clone();
        session.send_dialog_form(form.on_button(move |session, _| {
            if holder.still_valid(session) {
                holder.finish(session);
            }
        }));
    }
}
