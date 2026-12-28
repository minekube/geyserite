//! The windows to log in to a Microsoft account
//!
//! Ported from: org/geysermc/geyser/util/LoginEncryptionUtils.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/LoginEncryptionUtils.java

use std::sync::Arc;

use geyserite_minecraft_auth::MsaDeviceCode;

use crate::geyser::Geyser;
use crate::session::form::Form;
use crate::session::GeyserSession;
use crate::telemetry::EndReason;
use crate::text::GeyserLocale;

pub fn build_and_show_login_window(session: &GeyserSession) {
    if session.is_logged_in() {
        // Can happen if a window is cancelled during dimension switch
        return;
    }
    // So the time doesn't accelerate while we're here
    session.world_cache().reset_time_parameters(session);

    let form = Form::simple("geyser.auth.login.form.notice.title")
        .translated(translate_key, &session.locale())
        .content("geyser.auth.login.form.notice.desc")
        .button("geyser.auth.login.form.notice.btn_login.microsoft")
        .button("geyser.auth.login.form.notice.btn_disconnect");
    session.send_form(form.on_button(|session, button| match button {
        Some(0) => session.authenticate_with_microsoft_code(false),
        Some(_) => decline(session, &session.translate("geyser.auth.login.form.disconnect")),
        None => build_and_show_login_window(session),
    }));
}

fn decline(session: &GeyserSession, reason: &str) {
    session.telemetry().ends_because(EndReason::LoginDeclined);
    session.disconnect(reason);
}

fn translate_key(key: &str, locale: &str) -> String {
    GeyserLocale::get_player_locale_string(key, locale, &[])
}

/// Explains that the login of the player will be kept
pub fn build_and_show_consent_window(session: &GeyserSession) {
    let form = Form::simple("%gui.signIn")
        .translated(translate, &session.locale())
        .content("geyser.auth.login.save_token.warning\n\ngeyser.auth.login.save_token.proceed")
        .button("%gui.ok")
        .button("%gui.decline");
    session.send_form(form.on_button(authenticate_or_kick));
}

pub fn build_and_show_token_expired_window(session: &GeyserSession) {
    let form = Form::simple("geyser.auth.login.form.expired")
        .translated(translate, &session.locale())
        .content("geyser.auth.login.save_token.expired\n\ngeyser.auth.login.save_token.proceed")
        .button("%gui.ok");
    session.send_form(form.on_button(authenticate_or_kick));
}

fn authenticate_or_kick(session: &Arc<GeyserSession>, button: Option<usize>) {
    match button {
        Some(0) => session.authenticate_with_microsoft_code(true),
        _ => decline(session, "%disconnect.quitting"),
    }
}

/// Shows the code that a user must input into their browser
pub fn build_and_show_microsoft_code_window(session: &GeyserSession, code: &MsaDeviceCode) {
    let mut message =
        format!("%xbox.signin.website\n§b%xbox.signin.url§r\n%xbox.signin.enterCode\n§a{}", code.user_code);
    let timeout = Geyser::current_config().pending_authentication_timeout;
    if timeout != 0 {
        let timeout = GeyserLocale::get_player_locale_string(
            "geyser.auth.login.timeout",
            &session.locale(),
            &[&timeout.to_string()],
        );
        message += &format!("\n\n§r{timeout}");
    }
    let form = Form::modal("%xbox.signin", &message, "%gui.done", "%menu.disconnect");
    session.send_form(form.on_choice(|session, done| match done {
        Some(true) => {}
        Some(false) => decline(session, &session.translate("geyser.auth.login.form.disconnect")),
        None => build_and_show_login_window(session),
    }));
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
        GeyserLocale::load("en_US");
        let text = translate("%gui.ok\n\ngeyser.auth.login.save_token.proceed", "en_US");
        let lines: Vec<_> = text.split('\n').collect();
        assert_eq!(lines[..2], ["%gui.ok", ""]);
        assert_ne!(lines[2], "geyser.auth.login.save_token.proceed");
        assert!(!lines[2].is_empty());
    }
}
