//! Settings form utilities
//!
//! Ported from: org/geysermc/geyser/util/SettingsUtils.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/SettingsUtils.java
//!
//! Builds the settings form for the /settings command.

use bedrock_protocol_rs::packet::SetDifficultyPacket;

use crate::level::{GameRule, GameRuleType};
use crate::session::cache::{CooldownType, FormResponse, FormValue};
use crate::session::{CustomFormElement, GeyserSession};
use crate::text::{GeyserLocale, MinecraftLocale};

/// Permission for settings gamerules
pub const SETTINGS_GAMERULES_PERMISSION: &str = "geyser.settings.gamerules";

/// Build and send the settings form to the session
///
/// Based on Java's SettingsUtils.buildForm()
pub fn build_and_send_form(session: &GeyserSession) {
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
            let prefers = session.preferences_cache().read().prefers_show_coordinates();
            elements.push(CustomFormElement::toggle(
                translate_entry("%createWorldScreen.showCoordinates", &language),
                prefers,
            ));
        }

        if cooldown_shown {
            let current_cooldown = session.preferences_cache().read().cooldown_preference();
            let default_index = match current_cooldown {
                CooldownType::Title => 0,
                CooldownType::ActionBar => 1,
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

    // Check if player can edit gamerules
    let show_gamerules =
        session.op_permission_level() >= 2 || session.has_permission(SETTINGS_GAMERULES_PERMISSION);

    if show_gamerules {
        elements.push(CustomFormElement::label(translate_entry(
            "geyser.settings.title.game_rules",
            &language,
        )));

        // Add gamerule controls
        for gamerule in GameRule::VALUES {
            let label = format!("gamerule.{}", gamerule.java_id());
            let translated = MinecraftLocale::get_locale_string(&label, &language);

            match gamerule.rule_type() {
                GameRuleType::Boolean => {
                    let value = session.world_cache().get_game_rule_bool(*gamerule);
                    elements.push(CustomFormElement::toggle(translated, value));
                }
                GameRuleType::Integer => {
                    let value = session.world_cache().get_game_rule_int(*gamerule);
                    elements.push(CustomFormElement::input(
                        translated,
                        "",
                        value.to_string(),
                    ));
                }
            }
        }
    }

    // Create response handler
    let handler = {
        // Clone values needed for closure
        let show_coords = show_coordinates;
        let cooldown = cooldown_shown;
        let skulls = custom_skulls;
        let gamerules = show_gamerules;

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

                    if gamerules {
                        // Skip gamerules label
                        idx += 1;

                        for gamerule in GameRule::VALUES {
                            match gamerule.rule_type() {
                                GameRuleType::Boolean => {
                                    if let Some(FormValue::Bool(_value)) = values.get(idx) {
                                        // Session will update gamerule
                                    }
                                    idx += 1;
                                }
                                GameRuleType::Integer => {
                                    if let Some(FormValue::String(_s)) = values.get(idx) {
                                        // Session will update gamerule
                                    }
                                    idx += 1;
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        })
    };

    // Send the form
    let title = translate_entry("geyser.settings.title.main", &language);
    session.send_custom_form_with_handler(&title, &elements, Some(handler));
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
    let show_gamerules =
        session.op_permission_level() >= 2 || session.has_permission(SETTINGS_GAMERULES_PERMISSION);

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
                    0 => CooldownType::Title,
                    1 => CooldownType::ActionBar,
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

    if show_gamerules {
        // Skip gamerules label
        idx += 1;

        for gamerule in GameRule::VALUES {
            match gamerule.rule_type() {
                GameRuleType::Boolean => {
                    if let Some(FormValue::Bool(value)) = values.get(idx) {
                        let current = session.world_cache().get_game_rule_bool(*gamerule);
                        if *value != current {
                            session.set_game_rule(gamerule.java_id(), *value);
                        }
                    }
                    idx += 1;
                }
                GameRuleType::Integer => {
                    if let Some(FormValue::String(s)) = values.get(idx) {
                        if let Ok(value) = s.parse::<i32>() {
                            let current = session.world_cache().get_game_rule_int(*gamerule);
                            if value != current {
                                session.set_game_rule_int(gamerule.java_id(), value);
                            }
                        }
                    }
                    idx += 1;
                }
            }
        }
    }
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
