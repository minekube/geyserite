//! The windows to log in to a Microsoft account
//!
//! Ported from: org/geysermc/geyser/util/LoginEncryptionUtils.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/LoginEncryptionUtils.java

use std::sync::Arc;

use crate::auth::microsoft::MsaDeviceCode;
use crate::geyser::Geyser;
use crate::session::cache::{FormResponse, FormResponseHandler};
use crate::session::{FormButton, GeyserSession};
use crate::text::GeyserLocale;

/// A handler that gets the session as well. The session owns the handler, so that only keeps a
/// weak reference to it.
fn handler(
    session: &GeyserSession,
    handle: impl Fn(&Arc<GeyserSession>, FormResponse) + Send + Sync + 'static,
) -> Option<FormResponseHandler> {
    let session = session.get_arc().map(|session| Arc::downgrade(&session))?;
    Some(Box::new(move |response| {
        if let Some(session) = session.upgrade() {
            handle(&session, response);
        }
    }))
}

pub fn build_and_show_login_window(session: &GeyserSession) {
    if session.is_logged_in() {
        // Can happen if a window is cancelled during dimension switch
        return;
    }
    // So the time doesn't accelerate while we're here
    session.world_cache().reset_time_parameters(session);

    let buttons = [
        "geyser.auth.login.form.notice.btn_login.microsoft",
        "geyser.auth.login.form.notice.btn_disconnect",
    ]
    .map(|key| FormButton::new(&session.translate(key)));
    session.send_simple_form_with_handler(
        &session.translate("geyser.auth.login.form.notice.title"),
        &session.translate("geyser.auth.login.form.notice.desc"),
        &buttons,
        handler(session, |session, response| match response {
            FormResponse::SimpleButton(0) => session.authenticate_with_microsoft_code(false),
            FormResponse::SimpleButton(_) => session.disconnect(&session.translate("geyser.auth.login.form.disconnect")),
            _ => build_and_show_login_window(session),
        }),
    );
}

/// Explains that the login of the player will be kept
pub fn build_and_show_consent_window(session: &GeyserSession) {
    session.send_simple_form_with_handler(
        "%gui.signIn",
        &translate("geyser.auth.login.save_token.warning\n\ngeyser.auth.login.save_token.proceed", &session.locale()),
        &["%gui.ok", "%gui.decline"].map(FormButton::new),
        handler(session, authenticate_or_kick),
    );
}

pub fn build_and_show_token_expired_window(session: &GeyserSession) {
    session.send_simple_form_with_handler(
        &session.translate("geyser.auth.login.form.expired"),
        &translate("geyser.auth.login.save_token.expired\n\ngeyser.auth.login.save_token.proceed", &session.locale()),
        &[FormButton::new("%gui.ok")],
        handler(session, authenticate_or_kick),
    );
}

fn authenticate_or_kick(session: &Arc<GeyserSession>, response: FormResponse) {
    match response {
        FormResponse::SimpleButton(0) => session.authenticate_with_microsoft_code(true),
        _ => session.disconnect("%disconnect.quitting"),
    }
}

/// Shows the code that a user must input into their browser
pub fn build_and_show_microsoft_code_window(session: &GeyserSession, code: &MsaDeviceCode) {
    let mut message =
        format!("%xbox.signin.website\n§b%xbox.signin.url§r\n%xbox.signin.enterCode\n§a{}", code.user_code);
    let timeout = Geyser::current_config().pending_authentication_timeout;
    if timeout != 0 {
        let timeout =
            GeyserLocale::get_player_locale_string("geyser.auth.login.timeout", &session.locale(), &[&timeout.to_string()]);
        message += &format!("\n\n§r{timeout}");
    }
    session.send_modal_form_with_handler(
        "%xbox.signin",
        &message,
        "%gui.done",
        "%menu.disconnect",
        handler(session, |session, response| match response {
            FormResponse::ModalChoice(true) => {}
            FormResponse::ModalChoice(false) => {
                session.disconnect(&session.translate("geyser.auth.login.form.disconnect"));
            }
            _ => build_and_show_login_window(session),
        }),
    );
}

/// Translates every line, except those the game translates itself. They start with `%`.
fn translate(text: &str, locale: &str) -> String {
    let mut translated = String::new();
    for line in text.split_terminator('\n') {
        if line.starts_with('%') {
            translated += line;
        } else if line.len() > 1 {
            translated += &GeyserLocale::get_player_locale_string(line, locale, &[]);
        }
        translated.push('\n');
    }
    translated
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translates_only_our_own_lines() {
        GeyserLocale::load_bundled("en_US");
        let text = translate("%gui.ok\n\ngeyser.auth.login.save_token.proceed", "en_US");
        let lines: Vec<_> = text.split('\n').collect();
        assert_eq!(lines[..2], ["%gui.ok", ""]);
        assert_ne!(lines[2], "geyser.auth.login.save_token.proceed");
        assert!(!lines[2].is_empty());
    }
}
