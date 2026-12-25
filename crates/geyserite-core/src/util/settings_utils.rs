//! The form with the settings of a player
//!
//! Ported from: org/geysermc/geyser/util/SettingsUtils.java

use bedrock_protocol_rs::packet::{Difficulty as BedrockDifficulty, SetDifficultyPacket};

use crate::session::cache::{CooldownType, Difficulty, FormResponse, FormResponseHandler, FormValue};
use crate::session::{CustomFormElement, GeyserSession};
use crate::text::{GeyserLocale, MinecraftLocale};

const ICON: &str = "textures/ui/settings_glyph_color_2x.png";
/// In the order of the dropdown
const COOLDOWN_TYPES: [CooldownType; 3] = [CooldownType::Crosshair, CooldownType::Hotbar, CooldownType::Disabled];

/// For the settings command
pub fn send_form(session: &GeyserSession) {
    let (title, elements, handler) = build_form(session);
    session.send_custom_form_with_icon(&title, ICON, &elements, handler);
}

/// For the settings screen of the client, which wants the form in a packet of its own.
/// Returns the id of the form and its JSON.
pub fn register_form(session: &GeyserSession) -> (u32, String) {
    let (title, elements, handler) = build_form(session);
    session.build_and_register_custom_form(&title, Some(ICON), &elements, Some(handler))
}

fn build_form(session: &GeyserSession) -> (String, Vec<CustomFormElement>, FormResponseHandler) {
    let locale = session.locale();
    let translate = |key: &str| translate_entry(key, &locale);
    let mut elements = Vec::new();

    let preferences = session.preferences_cache().read();
    let show_coordinates = preferences.allow_show_coordinates;
    let cooldown_shown = preferences.has_cooldown();
    let custom_skulls = preferences.has_custom_skulls();

    if show_coordinates || cooldown_shown || custom_skulls {
        elements.push(CustomFormElement::label(translate("geyser.settings.title.client")));
    }
    if show_coordinates {
        let label = translate("%createWorldScreen.showCoordinates");
        elements.push(CustomFormElement::toggle(label, preferences.prefers_show_coordinates));
    }
    if cooldown_shown {
        let options = ["options.attack.crosshair", "options.attack.hotbar", "options.off"].map(translate);
        let current = COOLDOWN_TYPES.iter().position(|it| *it == preferences.cooldown_preference);
        elements.push(CustomFormElement::dropdown(
            translate("options.attackIndicator"),
            options.to_vec(),
            current.unwrap_or(0),
        ));
    }
    if custom_skulls {
        let label = translate("geyser.settings.option.customSkulls");
        elements.push(CustomFormElement::toggle(label, preferences.prefers_custom_skulls));
    }

    let handler = session.form_handler(move |session, response| {
        apply_difficulty_fix(session);
        let FormResponse::CustomData(answers) = response else { return };
        let mut answers = answers.iter().filter(|answer| !matches!(answer, FormValue::Null));
        // The server may have forbidden coordinates while the form was open
        if show_coordinates && session.preferences_cache().read().allow_show_coordinates {
            if let Some(FormValue::Bool(prefers)) = answers.next() {
                session.preferences_cache().write().prefers_show_coordinates = *prefers;
                session.update_show_coordinates();
            }
        }
        if cooldown_shown {
            if let Some(FormValue::Number(index)) = answers.next() {
                if let Some(cooldown) = COOLDOWN_TYPES.get(*index as usize) {
                    session.preferences_cache().write().cooldown_preference = *cooldown;
                }
            }
        }
        if custom_skulls {
            if let Some(FormValue::Bool(prefers)) = answers.next() {
                session.preferences_cache().write().prefers_custom_skulls = *prefers;
            }
        }
    });
    (translate("geyser.settings.title.main"), elements, handler)
}

/// Players can always eat in peaceful worlds, which is why Bedrock usually doesn't know about them.
/// The settings screen showed the real difficulty, so this hides it again.
fn apply_difficulty_fix(session: &GeyserSession) {
    if session.world_cache().difficulty() == Difficulty::Peaceful {
        session.send_packet(&SetDifficultyPacket::new(BedrockDifficulty::Easy));
    }
}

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
#[path = "settings_utils_tests.rs"]
mod tests;
