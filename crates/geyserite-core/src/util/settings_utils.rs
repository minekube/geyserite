//! The form with the settings of a player
//!
//! Ported from: org/geysermc/geyser/util/SettingsUtils.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/SettingsUtils.java

use bedrock_protocol_rs::packet::{Difficulty as BedrockDifficulty, SetDifficultyPacket};

use crate::geyser::Geyser;
use crate::session::cache::{CooldownType, Difficulty};
use crate::session::form::{Form, FormValues};
use crate::session::GeyserSession;
use crate::text::{GeyserLocale, MinecraftLocale};

/// In the order of the options
const COOLDOWN_TYPES: [CooldownType; 3] = [CooldownType::Crosshair, CooldownType::Hotbar, CooldownType::Disabled];

pub fn build_form(session: &GeyserSession) -> Form {
    let mut form = Form::custom("geyser.settings.title.main")
        .translated(translate_entry, &session.locale())
        .icon_path("textures/ui/settings_glyph_color_2x.png");

    let config = Geyser::current_config().gameplay;
    let preferences = session.preferences_cache().read();
    let show_coordinates = preferences.allow_show_coordinates();
    let cooldown_shown = config.cooldown_type != CooldownType::Disabled;
    let custom_skulls = config.max_visible_custom_skulls != 0;

    if show_coordinates || cooldown_shown || custom_skulls {
        form = form.label("geyser.settings.title.client");
    }
    if show_coordinates {
        form = form.toggle("%createWorldScreen.showCoordinates", preferences.prefers_show_coordinates());
    }
    if cooldown_shown {
        let options = ["options.attack.crosshair", "options.attack.hotbar", "options.off"];
        let current = COOLDOWN_TYPES.iter().position(|cooldown| *cooldown == preferences.cooldown_preference());
        form = form.dropdown("options.attackIndicator", &options, current.unwrap_or_default());
    }
    if custom_skulls {
        form = form.toggle("geyser.settings.option.customSkulls", preferences.prefers_custom_skulls());
    }
    drop(preferences);

    let apply = move |session: &GeyserSession, mut values: FormValues| {
        if show_coordinates {
            let show = values.next_toggle();
            // The server can have forbidden the coordinates while the form was open
            if session.preferences_cache().read().allow_show_coordinates() {
                session.preferences_cache().write().set_prefers_show_coordinates(show);
                session.update_show_coordinates();
            }
        }
        if cooldown_shown {
            if let Some(cooldown) = COOLDOWN_TYPES.get(values.next_index()) {
                session.preferences_cache().write().set_cooldown_preference(*cooldown);
            }
        }
        if custom_skulls {
            session.preferences_cache().write().set_prefers_custom_skulls(values.next_toggle());
        }
    };
    form.on_values(move |session, values| {
        apply_difficulty_fix(session);
        if let Some(values) = values {
            apply(session, values);
        }
    })
}

/// In peaceful difficulty the client doesn't let players eat, which Java does. So it only knows
/// about it while the settings are open.
fn apply_difficulty_fix(session: &GeyserSession) {
    if session.world_cache().difficulty() == Difficulty::Peaceful {
        session.send_packet(&SetDifficultyPacket::new(BedrockDifficulty::Easy));
    }
}

fn translate_entry(key: &str, locale: &str) -> String {
    if key.starts_with('%') {
        // The client translates these
        key.to_string()
    } else if key.starts_with("geyser.") {
        GeyserLocale::get_player_locale_string(key, locale, &[])
    } else {
        MinecraftLocale::get_locale_string(key, locale)
    }
}

#[cfg(test)]
mod tests {
    use bedrock_protocol_rs::packet::GameRulesChangedPacket;

    use super::*;

    #[tokio::test]
    async fn the_settings_are_applied() {
        let session = GeyserSession::shared_for_test().await;
        session.world_cache().set_difficulty(Difficulty::Peaceful);
        session.set_reduced_debug_info(false);
        session.take_sent::<GameRulesChangedPacket>();
        let coordinates_allowed = session.preferences_cache().read().allow_show_coordinates();
        assert!(coordinates_allowed);

        build_form(&session).respond(&session, "[null,false,2,false]");
        let preferences = session.preferences_cache().read();
        assert!(!preferences.prefers_show_coordinates());
        assert_eq!(preferences.cooldown_preference(), CooldownType::Disabled);
        assert!(!preferences.prefers_custom_skulls());
        drop(preferences);
        assert_eq!(session.take_sent::<GameRulesChangedPacket>().len(), 1);
        let difficulty = session.take_sent::<SetDifficultyPacket>();
        assert_eq!(difficulty[0].difficulty, BedrockDifficulty::Easy);

        // The form always shows what is set at the moment
        let form: serde_json::Value = serde_json::from_str(&build_form(&session).json()).unwrap();
        let defaults: Vec<_> = form["content"].as_array().unwrap().iter().map(|field| &field["default"]).collect();
        assert_eq!(serde_json::json!(defaults), serde_json::json!([null, false, 2, false]));
    }

    #[tokio::test]
    async fn coordinates_the_server_forbids_are_no_setting() {
        let session = GeyserSession::shared_for_test().await;
        session.set_reduced_debug_info(false);
        let form = build_form(&session);
        session.set_reduced_debug_info(true);
        session.take_sent::<GameRulesChangedPacket>();
        form.respond(&session, "[null,false,0,true]");
        assert!(session.preferences_cache().read().prefers_show_coordinates());
        assert!(session.take_sent::<GameRulesChangedPacket>().is_empty());

        assert!(!build_form(&session).json().contains("showCoordinates"));
    }
}
