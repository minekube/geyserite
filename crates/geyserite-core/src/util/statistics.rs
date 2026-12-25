//! The forms with the statistics of a player
//!
//! Ported from: org/geysermc/geyser/util/StatisticsUtils.java
//! Ported from: org/geysermc/geyser/util/StatisticFormatters.java
//! Ported from: org/geysermc/mcprotocollib/protocol/data/game/statistic/CustomStatistic.java

use geyserite_protocol_java::data::EntityType;
pub use geyserite_protocol_java::packets::StatisticCategory;

use crate::registry::populator::block::BlockRegistryPopulator;
use crate::registry::ItemRegistries;
use crate::session::cache::FormResponse;
use crate::session::{FormButton, GeyserSession};
use crate::text::{GeyserLocale, MinecraftLocale};

use StatisticFormat::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StatisticFormat {
    Integer,
    Tenths,
    /// In centimeters
    Distance,
    /// In ticks
    Time,
}

/// The general statistics. The index is their id.
const CUSTOM_STATISTICS: [(&str, StatisticFormat); 77] = [
    ("leave_game", Integer),
    ("play_time", Time),
    ("total_world_time", Time),
    ("time_since_death", Time),
    ("time_since_rest", Time),
    ("sneak_time", Time),
    ("walk_one_cm", Distance),
    ("crouch_one_cm", Distance),
    ("sprint_one_cm", Distance),
    ("walk_on_water_one_cm", Distance),
    ("fall_one_cm", Distance),
    ("climb_one_cm", Distance),
    ("fly_one_cm", Distance),
    ("walk_under_water_one_cm", Distance),
    ("minecart_one_cm", Distance),
    ("boat_one_cm", Distance),
    ("pig_one_cm", Distance),
    ("happy_ghast_one_cm", Distance),
    ("horse_one_cm", Distance),
    ("aviate_one_cm", Distance),
    ("swim_one_cm", Distance),
    ("strider_one_cm", Distance),
    ("nautilus_one_cm", Distance),
    ("jump", Integer),
    ("drop", Integer),
    ("damage_dealt", Tenths),
    ("damage_dealt_absorbed", Tenths),
    ("damage_dealt_resisted", Tenths),
    ("damage_taken", Tenths),
    ("damage_blocked_by_shield", Tenths),
    ("damage_absorbed", Tenths),
    ("damage_resisted", Tenths),
    ("deaths", Integer),
    ("mob_kills", Integer),
    ("animals_bred", Integer),
    ("player_kills", Integer),
    ("fish_caught", Integer),
    ("talked_to_villager", Integer),
    ("traded_with_villager", Integer),
    ("eat_cake_slice", Integer),
    ("fill_cauldron", Integer),
    ("use_cauldron", Integer),
    ("clean_armor", Integer),
    ("clean_banner", Integer),
    ("clean_shulker_box", Integer),
    ("interact_with_brewingstand", Integer),
    ("interact_with_beacon", Integer),
    ("inspect_dropper", Integer),
    ("inspect_hopper", Integer),
    ("inspect_dispenser", Integer),
    ("play_noteblock", Integer),
    ("tune_noteblock", Integer),
    ("pot_flower", Integer),
    ("trigger_trapped_chest", Integer),
    ("open_enderchest", Integer),
    ("enchant_item", Integer),
    ("play_record", Integer),
    ("interact_with_furnace", Integer),
    ("interact_with_crafting_table", Integer),
    ("open_chest", Integer),
    ("sleep_in_bed", Integer),
    ("open_shulker_box", Integer),
    ("open_barrel", Integer),
    ("interact_with_blast_furnace", Integer),
    ("interact_with_smoker", Integer),
    ("interact_with_lectern", Integer),
    ("interact_with_campfire", Integer),
    ("interact_with_cartography_table", Integer),
    ("interact_with_loom", Integer),
    ("interact_with_stonecutter", Integer),
    ("bell_ring", Integer),
    ("raid_trigger", Integer),
    ("raid_win", Integer),
    ("interact_with_anvil", Integer),
    ("interact_with_grindstone", Integer),
    ("target_hit", Integer),
    ("interact_with_smithing_table", Integer),
];

/// The title and the icon of each category, in the order of the menu
const CATEGORIES: [(StatisticCategory, &str, &str); 9] = [
    (StatisticCategory::Custom, "stat.generalButton", "textures/ui/World"),
    (
        StatisticCategory::BreakBlock,
        "stat.itemsButton - stat_type.minecraft.mined",
        "textures/items/iron_pickaxe",
    ),
    (
        StatisticCategory::BreakItem,
        "stat.itemsButton - stat_type.minecraft.broken",
        "textures/items/record_11",
    ),
    (
        StatisticCategory::CraftItem,
        "stat.itemsButton - stat_type.minecraft.crafted",
        "textures/blocks/crafting_table_side",
    ),
    (StatisticCategory::UseItem, "stat.itemsButton - stat_type.minecraft.used", "textures/ui/Wrenches1"),
    (
        StatisticCategory::PickedUpItem,
        "stat.itemsButton - stat_type.minecraft.picked_up",
        "textures/blocks/chest_front",
    ),
    (
        StatisticCategory::DropItem,
        "stat.itemsButton - stat_type.minecraft.dropped",
        "textures/ui/trash_default",
    ),
    (
        StatisticCategory::KillEntity,
        "stat.mobsButton - geyser.statistics.killed",
        "textures/items/diamond_sword",
    ),
    (
        StatisticCategory::KilledByEntity,
        "stat.mobsButton - geyser.statistics.killed_by",
        "textures/ui/wither_heart_flash",
    ),
];

/// All general statistics as if nothing had happened yet, so that the form lists every one of them
pub fn empty_statistics() -> impl Iterator<Item = ((StatisticCategory, i32), i32)> {
    (0..CUSTOM_STATISTICS.len() as i32).map(|id| ((StatisticCategory::Custom, id), 0))
}

/// Shows the categories
pub fn send_menu(session: &GeyserSession) {
    let locale = session.locale();
    let buttons =
        CATEGORIES.map(|(_, title, icon)| FormButton::with_path_image(translate(title, &locale), icon));
    let handler = session.form_handler(|session, response| {
        let FormResponse::SimpleButton(button) = response else { return };
        if let Some((category, title, _)) = CATEGORIES.get(button as usize) {
            send_category(session, *category, title);
        }
    });
    session.send_simple_form_with_handler(&translate("gui.stats", &locale), "", &buttons, Some(handler));
}

fn send_category(session: &GeyserSession, category: StatisticCategory, title: &str) {
    let locale = session.locale();
    let mut lines: Vec<String> = session
        .get_all_statistics()
        .into_iter()
        .filter(|((it, _), _)| *it == category)
        .filter_map(|((_, id), value)| line(category, id, value, &locale))
        .collect();
    lines.sort();

    let content = if lines.is_empty() {
        translate("geyser.statistics.none", &locale)
    } else {
        // Every other line is gray
        let lines = lines.iter().enumerate();
        lines.map(|(i, line)| line.clone() + if i % 2 == 0 { "§7\n" } else { "§r\n" }).collect()
    };

    let back = FormButton::with_path_image(translate("gui.back", &locale), "textures/gui/newgui/undo");
    let handler = session.form_handler(|session, response| {
        if let FormResponse::SimpleButton(_) = response {
            send_menu(session);
        }
    });
    session.send_simple_form_with_handler(&translate(title, &locale), &content, &[back], Some(handler));
}

/// The name and the value of a statistic
fn line(category: StatisticCategory, id: i32, value: i32, locale: &str) -> Option<String> {
    let index = usize::try_from(id).ok()?;
    let name = match category {
        StatisticCategory::Custom => {
            let (name, format) = CUSTOM_STATISTICS.get(index)?;
            let name = translate(&format!("stat.minecraft.{name}"), locale);
            return Some(format!("{name}: {}", format_value(value, *format)));
        }
        StatisticCategory::BreakBlock => {
            let block = BlockRegistryPopulator::java_block_identifiers().get(index)?;
            translate(&format!("block.{}", block.replace(':', ".")), locale)
        }
        StatisticCategory::KillEntity | StatisticCategory::KilledByEntity => {
            match EntityType::from_id(index as u32) {
                // Players are always called by their name everywhere else
                Some(EntityType::Player) => "Player".to_string(),
                Some(entity) => translate(&format!("entity.minecraft.{}", entity.name()), locale),
                None => "entity.unregistered_sadface".to_string(),
            }
        }
        _ => translate(&item_key(&ItemRegistries::java_items().get(index)?.java_identifier), locale),
    };
    Some(format!("{name}: {value}"))
}

/// Items that place a block of the same name are named like it
fn item_key(item: &str) -> String {
    let is_block = !matches!(item, "minecraft:air" | "minecraft:wheat")
        && BlockRegistryPopulator::java_block_identifiers().iter().any(|block| block.as_str() == item);
    format!("{}.{}", if is_block { "block" } else { "item" }, item.replace(':', "."))
}

fn format_value(value: i32, format: StatisticFormat) -> String {
    let number = f64::from(value);
    match format {
        Integer => with_separators(&value.to_string()),
        Tenths => decimal(number / 10.0),
        Distance => {
            let meters = number / 100.0;
            let kilometers = meters / 1000.0;
            if kilometers > 0.5 {
                decimal(kilometers) + " km"
            } else if meters > 0.5 {
                decimal(meters) + " m"
            } else {
                format!("{value} cm")
            }
        }
        Time => {
            let seconds = number / 20.0;
            let minutes = seconds / 60.0;
            let hours = minutes / 60.0;
            let days = hours / 24.0;
            let years = days / 365.0;
            let larger = [(years, " y"), (days, " d"), (hours, " h"), (minutes, " m")];
            let (time, unit) = larger.into_iter().find(|(time, _)| *time > 0.5).unwrap_or((seconds, " s"));
            decimal(time) + unit
        }
    }
}

fn decimal(value: f64) -> String {
    with_separators(&format!("{value:.2}"))
}

/// 1234567.89 becomes 1,234,567.89
fn with_separators(number: &str) -> String {
    let (sign, digits) = number.strip_prefix('-').map_or(("", number), |digits| ("-", digits));
    let (whole, fraction) = digits.split_at(digits.find('.').unwrap_or(digits.len()));
    let mut result = sign.to_string();
    for (i, digit) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 {
            result.push(',');
        }
        result.push(digit);
    }
    result + fraction
}

/// Titles may have two keys with a dash in between
fn translate(keys: &str, locale: &str) -> String {
    let translate = |key: &str| {
        if key.starts_with("geyser.") {
            GeyserLocale::get_player_locale_string(key, locale, &[])
        } else {
            MinecraftLocale::get_locale_string(key, locale)
        }
    };
    keys.split(" - ").map(translate).collect::<Vec<_>>().join(" - ")
}

#[cfg(test)]
#[path = "statistics_tests.rs"]
mod tests;
