//! The names of potions with custom effects, and the lines that describe these effects
//!
//! Ported from: org/geysermc/geyser/translator/item/ItemTranslator.java
//! Ported from: org/geysermc/geyser/item/type/PotionItem.java
//! Ported from: org/geysermc/geyser/item/type/TippedArrowItem.java

use geyserite_protocol_java::data::component::MobEffectInstance;
use geyserite_protocol_java::data::{DataComponentType, DataComponents, Effect, PotionContents};
use serde_json::{json, Value};

use super::item_name::item_name;
use crate::inventory::Potion;
use crate::item::tooltip_options;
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
    Effect::Freezing,
];

/// The name of a potion or a tipped arrow, `None` if Bedrock has the right one.
///
/// Java names them by their contents. Bedrock doesn't know all: its name is wrong if custom effects
/// are listed below, and if there is no potion at all.
///
/// Ported from: `PotionItem.potionName`
pub fn potion_name(patch: &DataComponents, components: &DataComponents, java_identifier: &str) -> Option<Value> {
    let Some(contents) = components.get_potion_contents() else {
        return item_name(patch);
    };
    let effects_shown = !contents.custom_effects.is_empty()
        && tooltip_options::from_components(patch).show_in_tooltip(DataComponentType::PotionContents);
    let name = match &contents.custom_name {
        Some(name) => name,
        None if !effects_shown && contents.potion_id != -1 => return None,
        None => Potion::from_java_id(contents.potion_id).map_or("empty", |potion| {
            let name = potion.java_identifier().trim_start_matches("minecraft:");
            // The variants of a potion have the same name
            name.strip_prefix("strong_").or_else(|| name.strip_prefix("long_")).unwrap_or(name)
        }),
    };
    let key = format!("item.{}.effect.{name}", java_identifier.replace(':', "."));
    Some(json!({ "translate": key }))
}

/// A line for every custom effect. Bedrock wraps names at line breaks, so they go behind the name.
///
/// Ported from: `ItemTranslator.getPotionEffectInfo`
pub fn effect_info(contents: &PotionContents, duration_scale: f32, tick_rate: f32, locale: &str) -> String {
    let seconds = |ticks: i32| ((ticks as f32 * duration_scale) as i32 as f32 / tick_rate) as i32;
    contents
        .custom_effects
        .iter()
        .map(|effect| format!("\n{}", effect_line(effect, seconds, locale)))
        .collect()
}

fn effect_line(
    MobEffectInstance { effect, details }: &MobEffectInstance,
    seconds: impl Fn(i32) -> i32,
    locale: &str,
) -> String {
    let mut text = json!({ "translate": format!("effect.minecraft.{}", effect.name()) });
    if details.amplifier != 0 {
        let potency = json!({ "translate": format!("potion.potency.{}", details.amplifier) });
        text = json!({ "translate": "potion.withAmplifier", "with": [text, potency] });
    }
    let duration = match details.duration {
        -1 => Some(json!({ "translate": "effect.duration.infinite" })),
        ticks if ticks > 20 => Some(json!({ "text": format_duration(seconds(ticks)) })),
        _ => None,
    };
    if let Some(duration) = duration {
        text = json!({ "translate": "potion.withDuration", "with": [text, duration] });
    }
    let color = if NEGATIVE_EFFECTS.contains(effect) { "red" } else { "blue" };
    convert_message(&json!({ "text": "", "color": color, "extra": [text] }).to_string(), locale)
}

fn format_duration(seconds: i32) -> String {
    // Geyser leaves out the hours: it only adds them for 60 minutes or more, but after it has taken
    // the hours out of the minutes. So one and a half hours are shown as 30:00.
    format!("{:02}:{:02}", seconds / 60 % 60, seconds % 60)
}

#[cfg(test)]
mod tests {
    use geyserite_protocol_java::data::component::MobEffectDetails;
    use geyserite_protocol_java::data::{DataComponentValue, TooltipDisplay};

    use super::*;
    use crate::text::MinecraftLocale;

    const LOCALE: &str = "xx_potions";

    fn load_locale() {
        let json = json!({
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
        let key = |contents: &PotionContents, patch: DataComponents| {
            let mut components = patch.clone();
            components.set_potion_contents(contents.clone());
            let name = potion_name(&patch, &components, "minecraft:tipped_arrow")?;
            Some(name["translate"].as_str()?.strip_prefix("item.minecraft.tipped_arrow.effect.")?.to_string())
        };
        let name = |contents: &PotionContents| key(contents, DataComponents::new());
        let mut contents = Potion::StrongHealing.to_component();
        assert_eq!(name(&contents), None);
        contents.custom_effects.push(effect(Effect::Speed, 0, 200));
        assert_eq!(name(&contents).unwrap(), "healing");
        contents.potion_id = Potion::LongLeaping.to_component().potion_id;
        assert_eq!(name(&contents).unwrap(), "leaping");

        // Nobody sees the effects, so the name of Bedrock is right
        let mut hidden = DataComponents::new();
        let display = TooltipDisplay {
            split_lines: true,
            hide_tooltip: false,
            hidden_components: vec![DataComponentType::PotionContents],
        };
        hidden.put(DataComponentType::TooltipDisplay, DataComponentValue::TooltipDisplay(Box::new(display)));
        assert_eq!(key(&contents, hidden), None);

        contents.potion_id = -1;
        assert_eq!(name(&contents).unwrap(), "empty");
        contents.custom_name = Some("brew".to_string());
        assert_eq!(name(&contents).unwrap(), "brew");
    }

    #[test]
    fn every_custom_effect_has_a_line() {
        load_locale();
        let scaled = |effects: Vec<MobEffectInstance>, duration_scale, tick_rate| {
            let contents = PotionContents { custom_effects: effects, ..PotionContents::new(-1) };
            effect_info(&contents, duration_scale, tick_rate, LOCALE)
        };
        let info = |effects| scaled(effects, 1.0, 20.0);
        assert_eq!(info(vec![]), "");
        // Arrows only have an eighth of the time, and faster ticks are over sooner
        let speed = || vec![effect(Effect::Speed, 0, 90 * 20)];
        assert_eq!(without_resets(&scaled(speed(), 0.125, 20.0)), "\n§9Speed (00:11)");
        assert_eq!(without_resets(&scaled(speed(), 1.0, 40.0)), "\n§9Speed (00:45)");
        let lines = info(vec![
            effect(Effect::Speed, 1, 90 * 20),
            effect(Effect::Poison, 0, -1),
            effect(Effect::Speed, 0, 20),
        ]);
        let lines: Vec<_> = lines.split('\n').skip(1).map(without_resets).collect();
        assert_eq!(lines, ["§9Speed II (01:30)", "§cPoison (∞)", "§9Speed"]);
        assert_eq!(format_duration(3 * 3600 + 5 * 60 + 9), "05:09", "Java leaves out the hours");
    }

    fn without_resets(line: &str) -> String {
        line.replace("§r", "")
    }
}
