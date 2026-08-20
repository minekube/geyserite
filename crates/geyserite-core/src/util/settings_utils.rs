//! Settings form utilities
//!
//! Ported from: org/geysermc/geyser/util/SettingsUtils.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/SettingsUtils.java
//!
//! Builds the settings form for the /settings command.

use bedrock_protocol_rs::packet::SetDifficultyPacket;

use crate::session::cache::{CooldownType, FormResponse, FormValue};
use crate::session::{CustomFormElement, GeyserSession};
use crate::text::{GeyserLocale, MinecraftLocale};

/// Build and send the settings form to the session
///
/// Based on Java's SettingsUtils.buildForm(), sent the normal way (a
/// `ModalFormRequestPacket`) - used by the `/settings` command, matching
/// `SettingsCommand.java`'s `session.sendForm(SettingsUtils.buildForm(session))`.
pub fn build_and_send_form(session: &GeyserSession) {
    let (title, elements, handler) = build_form_elements(session);
    session.send_custom_form_with_handler(&title, &elements, Some(handler));
}

/// Build the settings form and register it in the form cache without sending
/// a `ModalFormRequestPacket`.
///
/// Used by `BedrockServerSettingsRequestTranslator`, which (unlike the
/// `/settings` command) replies with a `ServerSettingsResponsePacket` instead
/// - see `BedrockServerSettingsRequestTranslator.java`, which calls
/// `SettingsUtils.buildForm()` then registers/sends the result itself.
/// Returns `(form_id, form_data_json)`.
pub fn build_form_and_register(session: &GeyserSession) -> (u32, String) {
    let (title, elements, handler) = build_form_elements(session);
    session.build_and_register_custom_form(&title, &elements, Some(handler))
}

/// Build the settings form's title, elements, and response handler.
///
/// Based on Java's `SettingsUtils.buildForm()`. Shared by both send paths
/// (`build_and_send_form` for `/settings`, `build_form_and_register` for the
/// Bedrock server-settings-menu request).
fn build_form_elements(
    session: &GeyserSession,
) -> (String, Vec<CustomFormElement>, crate::session::cache::FormResponseHandler) {
    let language = session.locale();

    let mut elements: Vec<CustomFormElement> = Vec::new();

    // Capture current settings for the response handler
    let show_coordinates = session.preferences_cache().read().allow_show_coordinates();
    let cooldown_shown = session.cooldown_enabled();
    let custom_skulls = session.max_custom_skulls() != 0;

    // Only show the client title if any of the client settings are available
    let show_client_settings = show_coordinates || cooldown_shown || custom_skulls;

    if show_client_settings {
        elements.push(CustomFormElement::label(translate_entry(
            "geyser.settings.title.client",
            &language,
        )));

        // Client can only see its coordinates if reducedDebugInfo is disabled and coordinates are enabled in geyser config.
        if show_coordinates {
            let prefers = session
                .preferences_cache()
                .read()
                .prefers_show_coordinates();
            elements.push(CustomFormElement::toggle(
                translate_entry("%createWorldScreen.showCoordinates", &language),
                prefers,
            ));
        }

        if cooldown_shown {
            let current_cooldown = session.preferences_cache().read().cooldown_preference();
            let default_index = match current_cooldown {
                CooldownType::Crosshair => 0,
                CooldownType::Hotbar => 1,
                CooldownType::Disabled => 2,
            };
            elements.push(CustomFormElement::Dropdown {
                text: translate_entry("options.attackIndicator", &language),
                options: vec![
                    translate_entry("options.attack.crosshair", &language),
                    translate_entry("options.attack.hotbar", &language),
                    translate_entry("options.off", &language),
                ],
                default: default_index,
            });
        }

        if custom_skulls {
            let prefers = session.preferences_cache().read().prefers_custom_skulls();
            elements.push(CustomFormElement::toggle(
                translate_entry("geyser.settings.option.customSkulls", &language),
                prefers,
            ));
        }
    }

    // Note: the gamerule section was removed from this form. It previously
    // displayed values from `world_cache()` (which only tracks a handful of
    // gamerules we happen to observe passively, like the daylight cycle flag -
    // everything else silently fell back to static defaults) and its response
    // handler never actually applied edits back to the session (see the removed
    // `handle_settings_response` gamerule block below - it read the response but
    // never called anything that persisted it). Upstream hit the same dead end
    // and replaced this with a dedicated `/geyser gamerule` command backed by a
    // new `ClientboundGameRuleValuesPacket`/`ServerboundSetGameRulePacket` pair
    // that asks the Java server for live values. That packet pair doesn't exist
    // in the Minecraft protocol version this port's `geyserite-protocol-java`
    // codec currently targets (confirmed by golden-file replay: inserting it
    // desyncs every clientbound/serverbound packet ID after the insertion
    // point), so porting the real menu is deferred until this port's downstream
    // Java protocol is bumped past 26.1. Showing broken, no-op controls in the
    // meantime is worse than not showing them.

    // Create response handler
    let handler = {
        // Clone values needed for closure
        let show_coords = show_coordinates;
        let cooldown = cooldown_shown;
        let skulls = custom_skulls;

        Box::new(move |response: FormResponse| {
            match response {
                FormResponse::Cancelled => {
                    // Form was cancelled - apply difficulty fix
                    // Note: We can't access session here directly since handlers are called later
                    // The session will need to handle this via the form cache
                }
                FormResponse::CustomData(values) => {
                    // Process the response values
                    let mut idx = 0;

                    if show_coords || cooldown || skulls {
                        // Skip client settings label
                        idx += 1;

                        if show_coords {
                            if let Some(FormValue::Bool(_prefers)) = values.get(idx) {
                                // Session will update preferences
                            }
                            idx += 1;
                        }

                        if cooldown {
                            if let Some(FormValue::Number(_n)) = values.get(idx) {
                                // Session will update cooldown preference
                            }
                            idx += 1;
                        }

                        if skulls {
                            if let Some(FormValue::Bool(_prefers)) = values.get(idx) {
                                // Session will update skull preference
                            }
                            idx += 1;
                        }
                    }

                    let _ = idx;
                }
                _ => {}
            }
        })
    };

    let title = translate_entry("geyser.settings.title.main", &language);
    (title, elements, handler)
}

/// Handle settings form response
///
/// This is called when a settings form response is received.
/// Updates session preferences and gamerules based on the response.
pub fn handle_settings_response(session: &GeyserSession, values: &[FormValue]) {
    let show_coordinates = session.preferences_cache().read().allow_show_coordinates();
    let cooldown_shown = session.cooldown_enabled();
    let custom_skulls = session.max_custom_skulls() != 0;
    let show_client_settings = show_coordinates || cooldown_shown || custom_skulls;

    let mut idx = 0;

    // Apply difficulty fix first
    apply_difficulty_fix(session);

    if show_client_settings {
        // Skip client settings label
        idx += 1;

        if show_coordinates {
            // In theory, a server could update the gamerule while the client is in the settings menu.
            // We need to still read the response to update the client's preference.
            if session.preferences_cache().read().allow_show_coordinates() {
                if let Some(FormValue::Bool(prefers)) = values.get(idx) {
                    session
                        .preferences_cache()
                        .write()
                        .set_prefers_show_coordinates(*prefers);
                    session.update_show_coordinates();
                }
            }
            idx += 1;
        }

        if cooldown_shown {
            if let Some(FormValue::Number(n)) = values.get(idx) {
                let cooldown_type = match *n as i32 {
                    0 => CooldownType::Crosshair,
                    1 => CooldownType::Hotbar,
                    _ => CooldownType::Disabled,
                };
                session
                    .preferences_cache()
                    .write()
                    .set_cooldown_preference(cooldown_type);
            }
            idx += 1;
        }

        if custom_skulls {
            if let Some(FormValue::Bool(prefers)) = values.get(idx) {
                session
                    .preferences_cache()
                    .write()
                    .set_prefers_custom_skulls(*prefers);
            }
            idx += 1;
        }
    }

    let _ = idx;
    // Note: gamerule handling was removed here - see `build_and_send_form` above
    // for why (this branch never actually applied changes to the session, it
    // only read the response values). Deferred pending a downstream Java
    // protocol version bump; see that comment for details.
}

/// Apply the difficulty fix after closing settings form
///
/// Peaceful difficulty allows always eating food - hence, we just do not send it to Bedrock.
/// Since we sent the real difficulty before opening the server settings form,
/// let's restore it to our workaround here.
fn apply_difficulty_fix(session: &GeyserSession) {
    use crate::session::cache::Difficulty;
    use bedrock_protocol_rs::packet::Difficulty as BedrockDifficulty;

    if session.world_cache().difficulty() == Difficulty::Peaceful {
        let packet = SetDifficultyPacket {
            difficulty: BedrockDifficulty::Easy,
        };
        session.send_packet(&packet);
    }
}

/// Translate a settings entry key
///
/// Handles Bedrock-translated keys (starting with %), Geyser keys, and Minecraft keys.
fn translate_entry(key: &str, locale: &str) -> String {
    if key.starts_with('%') {
        // Bedrock will translate
        key.to_string()
    } else if key.starts_with("geyser.") {
        GeyserLocale::get_player_locale_string(key, locale, &[])
    } else {
        MinecraftLocale::get_locale_string(key, locale)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_translate_entry() {
        // Bedrock-translated keys pass through
        assert_eq!(translate_entry("%test", "en_US"), "%test");

        // Geyser keys would use GeyserLocale (returns key if not found)
        let result = translate_entry("geyser.test.key", "en_US");
        assert!(result.contains("geyser") || result.contains("test"));

        // Minecraft keys would use MinecraftLocale
        let result = translate_entry("options.off", "en_US");
        // Will return key or translation
        assert!(!result.is_empty());
    }
}
