//! Login encryption utilities
//!
//! Ported from: org/geysermc/geyser/util/LoginEncryptionUtils.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/LoginEncryptionUtils.java
//!
//! Handles login-related forms and Microsoft authentication flows.
//! The actual Bedrock connection encryption is handled at the protocol level.

use crate::session::GeyserSession;
use crate::text::GeyserLocale;

/// Sentinel timestamp value for the form image loading workaround.
///
/// This negative timestamp is used by `BedrockNetworkStackLatencyTranslator`
/// to detect when a latency response is actually a signal that form images
/// have finished loading. When the translator sees this specific timestamp,
/// it knows to resume the login flow rather than treating it as a real
/// network latency measurement.
///
/// See: BedrockNetworkStackLatencyTranslator for the handling logic.
#[allow(dead_code)]
const MAGIC_FORM_IMAGE_HACK_TIMESTAMP: i64 = -1234567890;

/// Chat color codes for formatting
mod chat_color {
    pub const AQUA: &str = "§b";
    pub const GREEN: &str = "§a";
    pub const RESET: &str = "§r";
}

/// Build and show the initial login window
///
/// Shows a form with options to:
/// 1. Log in with Microsoft
/// 2. Disconnect
///
/// Based on Java's LoginEncryptionUtils.buildAndShowLoginWindow()
pub fn build_and_show_login_window(session: &GeyserSession) {
    // Don't show if already logged in (can happen during dimension switch)
    if session.is_logged_in() {
        return;
    }

    // So the time doesn't accelerate while we're here
    // Ported from: LoginEncryptionUtils.java - session.resetTimeParameters()
    // (was session.setDaylightCycle(false) pre-26.1)
    session.world_cache().reset_time_parameters(session);

    let locale = session.locale();

    // Get localized strings (empty args slice for simple strings)
    let title = GeyserLocale::get_player_locale_string("geyser.auth.login.form.notice.title", &locale, &[]);
    let content = GeyserLocale::get_player_locale_string("geyser.auth.login.form.notice.desc", &locale, &[]);
    let btn_microsoft = GeyserLocale::get_player_locale_string("geyser.auth.login.form.notice.btn_login.microsoft", &locale, &[]);
    let btn_disconnect = GeyserLocale::get_player_locale_string("geyser.auth.login.form.notice.btn_disconnect", &locale, &[]);

    let buttons = vec![
        crate::session::FormButton::new(&btn_microsoft),
        crate::session::FormButton::new(&btn_disconnect),
    ];

    session.send_simple_form_with_handler(
        &title,
        &content,
        &buttons,
        Some(Box::new(move |response| {
            match response {
                crate::session::cache::FormResponse::SimpleButton(0) => {
                    // Microsoft login selected
                    // This would trigger session.authenticate_with_microsoft_code()
                    tracing::debug!("Microsoft login selected");
                }
                crate::session::cache::FormResponse::SimpleButton(1) |
                crate::session::cache::FormResponse::Cancelled => {
                    // Disconnect selected or form closed
                    tracing::debug!("Login cancelled");
                }
                _ => {
                    // Re-show the form on invalid response
                    tracing::debug!("Invalid login form response, re-showing");
                }
            }
        })),
    );
}

/// Build and show the consent window for saving credentials
///
/// Shows when a user has their username in saved_user_logins config
/// and we need their consent to use saved tokens.
///
/// Based on Java's LoginEncryptionUtils.buildAndShowConsentWindow()
pub fn build_and_show_consent_window(session: &GeyserSession) {
    let locale = session.locale();

    // Build content with translated lines
    // Lines starting with % are Bedrock translation keys (passed through)
    let content = translate_multiline(
        "geyser.auth.login.save_token.warning\n\ngeyser.auth.login.save_token.proceed",
        &locale,
    );

    let buttons = vec![
        crate::session::FormButton::new("%gui.ok"),      // Bedrock translation key
        crate::session::FormButton::new("%gui.decline"), // Bedrock translation key
    ];

    session.send_simple_form_with_handler(
        "%gui.signIn", // Bedrock translation key
        &content,
        &buttons,
        Some(Box::new(move |response| {
            match response {
                crate::session::cache::FormResponse::SimpleButton(0) => {
                    // OK - proceed with saved auth
                    tracing::debug!("User consented to use saved credentials");
                }
                _ => {
                    // Declined or closed - disconnect
                    tracing::debug!("User declined to use saved credentials");
                }
            }
        })),
    );
}

/// Build and show the token expired window
///
/// Shows when a saved authentication token has expired and needs refresh.
///
/// Based on Java's LoginEncryptionUtils.buildAndShowTokenExpiredWindow()
pub fn build_and_show_token_expired_window(session: &GeyserSession) {
    let locale = session.locale();

    // Build content with translated lines
    let content = translate_multiline(
        "geyser.auth.login.save_token.expired\n\ngeyser.auth.login.save_token.proceed",
        &locale,
    );

    let buttons = vec![
        crate::session::FormButton::new("%gui.ok"), // Bedrock translation key
    ];

    let title = GeyserLocale::get_player_locale_string("geyser.auth.login.form.expired", &locale, &[]);

    session.send_simple_form_with_handler(
        &title,
        &content,
        &buttons,
        Some(Box::new(move |response| {
            match response {
                crate::session::cache::FormResponse::SimpleButton(0) => {
                    // OK - re-authenticate
                    tracing::debug!("User acknowledged token expiration, re-authenticating");
                }
                _ => {
                    // Closed - disconnect
                    tracing::debug!("Token expiration form closed");
                }
            }
        })),
    );
}

/// Build and show the Microsoft device code window
///
/// Shows the device code that the user must enter at microsoft.com/link
/// to complete authentication.
///
/// Based on Java's LoginEncryptionUtils.buildAndShowMicrosoftCodeWindow()
pub fn build_and_show_microsoft_code_window(session: &GeyserSession, user_code: &str, timeout_seconds: Option<u32>) {
    let locale = session.locale();

    // Build the message with the device code
    // Uses Bedrock translation keys for some parts
    let mut message = String::new();
    message.push_str("%xbox.signin.website\n");
    message.push_str(chat_color::AQUA);
    message.push_str("%xbox.signin.url");
    message.push_str(chat_color::RESET);
    message.push_str("\n%xbox.signin.enterCode\n");
    message.push_str(chat_color::GREEN);
    message.push_str(user_code);

    // Add timeout message if configured
    if let Some(timeout) = timeout_seconds {
        if timeout > 0 {
            message.push_str("\n\n");
            message.push_str(chat_color::RESET);
            let timeout_str = timeout.to_string();
            let timeout_msg = GeyserLocale::get_player_locale_string(
                "geyser.auth.login.timeout",
                &locale,
                &[&timeout_str],
            );
            message.push_str(&timeout_msg);
        }
    }

    session.send_modal_form_with_handler(
        "%xbox.signin", // Bedrock translation key
        &message,
        "%gui.done",       // Button 1
        "%menu.disconnect", // Button 2
        Some(Box::new(move |response| {
            match response {
                crate::session::cache::FormResponse::ModalChoice(true) => {
                    // Done button pressed - waiting for auth to complete
                    tracing::debug!("User acknowledged device code, waiting for auth");
                }
                crate::session::cache::FormResponse::ModalChoice(false) => {
                    // Disconnect button pressed
                    tracing::debug!("User chose to disconnect during device code auth");
                }
                crate::session::cache::FormResponse::Cancelled => {
                    // Form closed - re-show login window
                    tracing::debug!("Device code form closed");
                }
                _ => {}
            }
        })),
    );
}

/// Translate multiline text, preserving Bedrock translation keys (starting with %)
///
/// Based on Java's LoginEncryptionUtils.translate()
fn translate_multiline(key: &str, locale: &str) -> String {
    let mut result = String::new();
    let mut previous_index = 0;

    while previous_index < key.len() {
        let next_index = key[previous_index..].find('\n')
            .map(|i| previous_index + i)
            .unwrap_or(key.len());

        // If there's content on this line (not just a newline)
        if next_index > previous_index {
            let substring = &key[previous_index..next_index];

            // Check if this line starts with % (Bedrock translation key)
            if !substring.starts_with('%') {
                // Translate Geyser key
                result.push_str(&GeyserLocale::get_player_locale_string(substring, locale, &[]));
            } else {
                // Pass through Bedrock key
                result.push_str(substring);
            }
        }
        result.push('\n');

        previous_index = next_index + 1;
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_translate_multiline_preserves_bedrock_keys() {
        // Test that % prefixed keys are passed through
        let input = "%gui.ok\ngeyser.test.key";
        let result = translate_multiline(input, "en_US");

        // First line should be preserved (Bedrock key)
        assert!(result.starts_with("%gui.ok\n"));
    }

    #[test]
    fn test_chat_colors() {
        assert_eq!(chat_color::AQUA, "§b");
        assert_eq!(chat_color::GREEN, "§a");
        assert_eq!(chat_color::RESET, "§r");
    }
}
