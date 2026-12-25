//! The names of potions with custom effects, and the lines that describe these effects
//!
//! Ported from: org/geysermc/geyser/translator/item/ItemTranslator.java

use geyserite_protocol_java::data::component::MobEffectInstance;
use geyserite_protocol_java::data::{Effect, PotionContents};
use serde_json::json;

use crate::inventory::Potion;
use crate::translator::text::convert_message;

const NEGATIVE_EFFECTS: &[Effect] = &[
    Effect::Slowness,
    Effect::MiningFatigue,
    Effect::InstantDamage,
    Effect::Nausea,
    Effect::Blindness,
    Effect::Hunger,
    Effect::Weakness,
    Effect::Poison,
    Effect::Wither,
    Effect::Levitation,
    Effect::Unluck,
    Effect::Darkness,
    Effect::WindCharged,
    Effect::Weaving,
    Effect::Oozing,
    Effect::Infested,
];

/// The name of a potion that Bedrock doesn't know. It knows all that only have a potion type.
///
/// Ported from: `ItemTranslator.getPotionName`
pub fn potion_name(contents: &PotionContents, java_identifier: &str, locale: &str) -> Option<String> {
    let potion = Potion::from_java_id(contents.potion_id()).map_or("empty", |potion| {
        potion.java_identifier().trim_start_matches("minecraft:")
    });
    let name = match &contents.custom_name {
        Some(name) => name,
        None if !contents.custom_effects.is_empty() => potion,
        None => return None,
    };
    let key = format!("item.{}.effect.{name}", java_identifier.replace(':', "."));
    Some(convert_message(&json!({ "translate": key }).to_string(), locale))
}

/// A line for every custom effect. Bedrock wraps names at line breaks, so they go behind the name.
///
/// Ported from: `ItemTranslator.getPotionEffectInfo`
pub fn effect_info(contents: &PotionContents, locale: &str) -> String {
    contents
        .custom_effects
        .iter()
        .map(|effect| format!("\n{}", effect_line(effect, locale)))
        .collect()
}

fn effect_line(MobEffectInstance { effect, details }: &MobEffectInstance, locale: &str) -> String {
    let mut text = json!({ "translate": format!("effect.minecraft.{}", effect.name()) });
    if details.amplifier != 0 {
        let potency = json!({ "translate": format!("potion.potency.{}", details.amplifier) });
        text = json!({ "translate": "potion.withAmplifier", "with": [text, potency] });
    }
    let duration = match details.duration {
        -1 => Some(json!({ "translate": "effect.duration.infinite" })),
        ticks if ticks > 20 => Some(json!({ "text": format_duration(ticks / 20) })),
        _ => None,
    };
    if let Some(duration) = duration {
        text = json!({ "translate": "potion.withDuration", "with": [text, duration] });
    }
    let color = if NEGATIVE_EFFECTS.contains(effect) { "red" } else { "blue" };
    convert_message(&json!({ "text": "", "color": color, "extra": [text] }).to_string(), locale)
}

fn format_duration(seconds: i32) -> String {
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours:02}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes:02}:{seconds:02}")
    }
}

#[cfg(test)]
mod tests {
    use geyserite_protocol_java::data::component::MobEffectDetails;

    use super::*;
    use crate::text::MinecraftLocale;

    const LOCALE: &str = "xx_potions";

    fn load_locale() {
        let json = json!({
            "item.minecraft.splash_potion.effect.strong_healing": "Splash Potion of Healing",
            "item.minecraft.splash_potion.effect.empty": "Splash Uncraftable Potion",
            "item.minecraft.splash_potion.effect.brew": "Special brew",
            "effect.minecraft.speed": "Speed",
            "effect.minecraft.poison": "Poison",
            "effect.duration.infinite": "∞",
            "potion.potency.1": "II",
            "potion.withAmplifier": "%s %s",
            "potion.withDuration": "%s (%s)",
        });
        MinecraftLocale::load_locale_from_string(LOCALE, &json.to_string()).unwrap();
    }

    fn effect(effect: Effect, amplifier: i32, duration: i32) -> MobEffectInstance {
        let details = MobEffectDetails {
            amplifier,
            duration,
            ambient: false,
            show_particles: true,
            show_icon: true,
            hidden_effect: None,
        };
        MobEffectInstance { effect, details }
    }

    #[test]
    fn only_potions_with_something_custom_need_a_name() {
        load_locale();
        let name = |contents: &PotionContents| potion_name(contents, "minecraft:splash_potion", LOCALE);
        let mut contents = Potion::StrongHealing.to_component();
        assert_eq!(name(&contents), None);
        contents.custom_effects.push(effect(Effect::Speed, 0, 200));
        assert_eq!(name(&contents).unwrap(), "§rSplash Potion of Healing");
        contents.potion_id = -1;
        assert_eq!(name(&contents).unwrap(), "§rSplash Uncraftable Potion");
        contents.custom_name = Some("brew".to_string());
        assert_eq!(name(&contents).unwrap(), "§rSpecial brew");
    }

    #[test]
    fn every_custom_effect_has_a_line() {
        load_locale();
        let info = |effects: Vec<MobEffectInstance>| {
            let contents = PotionContents { custom_effects: effects, ..PotionContents::new(-1) };
            effect_info(&contents, LOCALE)
        };
        assert_eq!(info(vec![]), "");
        let lines = info(vec![
            effect(Effect::Speed, 1, 90 * 20),
            effect(Effect::Poison, 0, -1),
            effect(Effect::Speed, 0, 20),
        ]);
        let lines: Vec<_> = lines.split('\n').skip(1).map(without_resets).collect();
        assert_eq!(lines, ["§9Speed II (01:30)", "§cPoison (∞)", "§9Speed"]);
        assert_eq!(format_duration(3 * 3600 + 5 * 60 + 9), "03:05:09");
    }

    fn without_resets(line: &str) -> String {
        line.replace("§r", "")
    }
}
