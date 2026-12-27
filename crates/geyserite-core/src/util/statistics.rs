//! The statistics of the player in a form
//!
//! Ported from: org/geysermc/geyser/util/StatisticsUtils.java
//! Ported from: org/geysermc/geyser/util/StatisticFormatters.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/StatisticsUtils.java

use geyserite_protocol_java::packets::Statistic;
use geyserite_protocol_java::packets::StatisticCategory::{self, *};

use crate::entity::definitions::JavaEntityType;
use crate::level::block::JavaBlock;
use crate::registry::java::{JavaRegistries, JavaRegistryProvider};
use crate::session::form::Form;
use crate::session::GeyserSession;
use crate::text::{GeyserLocale, MinecraftLocale};
use crate::util::entity_utils::translated_entity_name;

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

/// Name and format of the statistics that don't belong to a block, an item or an entity
///
/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/statistic/CustomStatistic.java
const CUSTOM: [(&str, StatisticFormat); 78] = [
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
    ("sleep_in_straw_bed", Integer),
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

/// The buttons of the menu with their images
const CATEGORIES: [(StatisticCategory, &str, &str); 9] = [
    (Custom, "stat.generalButton", "textures/ui/World"),
    (BreakBlock, "stat.itemsButton - stat_type.minecraft.mined", "textures/items/iron_pickaxe"),
    (BreakItem, "stat.itemsButton - stat_type.minecraft.broken", "textures/items/record_11"),
    (CraftItem, "stat.itemsButton - stat_type.minecraft.crafted", "textures/blocks/crafting_table_side"),
    (UseItem, "stat.itemsButton - stat_type.minecraft.used", "textures/ui/Wrenches1"),
    (PickedUpItem, "stat.itemsButton - stat_type.minecraft.picked_up", "textures/blocks/chest_front"),
    (DropItem, "stat.itemsButton - stat_type.minecraft.dropped", "textures/ui/trash_default"),
    (KillEntity, "stat.mobsButton - geyser.statistics.killed", "textures/items/diamond_sword"),
    (KilledByEntity, "stat.mobsButton - geyser.statistics.killed_by", "textures/ui/wither_heart_flash"),
];

/// The general statistics of a new player. The server only sends the ones that changed, and the form
/// shows all of them.
pub fn untouched_statistics() -> impl Iterator<Item = (Statistic, i32)> {
    (0..CUSTOM.len() as i32).map(|stat_id| (Statistic { category: Custom, stat_id }, 0))
}

pub fn build_and_send_statistics_menu(session: &GeyserSession) {
    let form = Form::simple("gui.stats").translated(translate, &session.locale());
    let form = CATEGORIES.iter().fold(form, |form, (_, name, image)| form.image_button(name, image));
    session.send_form(form.on_button(|session, button| {
        if let Some(button) = button {
            send_category(session, button);
        }
    }));
}

fn send_category(session: &GeyserSession, index: usize) {
    let locale = session.locale();
    let (category, title, _) = CATEGORIES[index];

    let mut lines: Vec<String> = session
        .statistics()
        .into_iter()
        .filter(|(statistic, _)| statistic.category == category)
        .filter_map(|(statistic, value)| {
            let (name, value) = name_and_value(category, statistic.stat_id, value, &locale)?;
            Some(format!("{name}: {value}"))
        })
        .collect();
    lines.sort_unstable();

    let content = if lines.is_empty() {
        translate("geyser.statistics.none", &locale)
    } else {
        // Every other line is gray
        let colors = ["\u{a7}7\n", "\u{a7}r\n"].into_iter().cycle();
        lines.into_iter().zip(colors).map(|(line, color)| line + color).collect()
    };

    let form = Form::simple(&translate(title, &locale))
        .content(&content)
        .image_button(&translate("gui.back", &locale), "textures/gui/newgui/undo");
    session.send_form(form.on_button(|session, button| {
        if button.is_some() {
            build_and_send_statistics_menu(session);
        }
    }));
}

/// Nothing for ids that this version doesn't have
fn name_and_value(category: StatisticCategory, id: i32, value: i32, locale: &str) -> Option<(String, String)> {
    let index = usize::try_from(id).ok()?;
    let key = match category {
        Custom => {
            let (name, format) = CUSTOM.get(index)?;
            return Some((translate(&format!("stat.minecraft.{name}"), locale), format_statistic(value, *format)));
        }
        KillEntity | KilledByEntity => {
            let name = match JavaEntityType::from_id(id as u32) {
                Some(entity_type) => translated_entity_name(entity_type, locale),
                None => "entity.unregistered_sadface".to_string(),
            };
            return Some((name, value.to_string()));
        }
        BreakBlock => {
            let block = JavaRegistryProvider::default().registry(JavaRegistries::BLOCK).key(id)?.to_string();
            format!("block.{}", block.replace(':', "."))
        }
        BreakItem | CraftItem | UseItem | PickedUpItem | DropItem => {
            item_translation_key(JavaRegistryProvider::default().registry(JavaRegistries::ITEM).key(id)?)
        }
    };
    // Only the general statistics have a format in Java
    Some((translate(&key, locale), value.to_string()))
}

/// Items that place a block of the same name are named after it.
///
/// Ported from: `Item.translationKey()` and `BlockItem.translationKey()`
fn item_translation_key(identifier: &str) -> String {
    // The only items with the name of a block that they don't place
    let is_block =
        !matches!(identifier, "minecraft:air" | "minecraft:wheat") && JavaBlock::by_identifier(identifier).is_some();
    format!("{}.{}", if is_block { "block" } else { "item" }, identifier.replace(':', "."))
}

fn translate(keys: &str, locale: &str) -> String {
    let translated = keys.split(" - ").map(|key| {
        if key.starts_with("geyser.") {
            GeyserLocale::get_player_locale_string(key, locale, &[])
        } else {
            MinecraftLocale::get_locale_string(key, locale)
        }
    });
    translated.collect::<Vec<_>>().join(" - ")
}

fn format_statistic(value: i32, format: StatisticFormat) -> String {
    let number = f64::from(value);
    match format {
        Integer => group_thousands(&value.to_string()),
        Tenths => decimal(number / 10.0),
        Distance => {
            let meters = number / 100.0;
            let kilometers = meters / 1000.0;
            if kilometers > 0.5 {
                format!("{} km", decimal(kilometers))
            } else if meters > 0.5 {
                format!("{} m", decimal(meters))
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
            let units = [(years, "y"), (days, "d"), (hours, "h"), (minutes, "m")];
            let (time, unit) = units.into_iter().find(|(time, _)| *time > 0.5).unwrap_or((seconds, "s"));
            format!("{} {unit}", decimal(time))
        }
    }
}

fn decimal(value: f64) -> String {
    group_thousands(&format!("{value:.2}"))
}

fn group_thousands(number: &str) -> String {
    let (sign, number) = number.strip_prefix('-').map_or(("", number), |number| ("-", number));
    let (whole, fraction) = number.split_at(number.find('.').unwrap_or(number.len()));
    let mut grouped = sign.to_string();
    for (i, digit) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    grouped + fraction
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Arc;

    use bedrock_protocol_rs::packet::{ModalFormRequestPacket, ModalFormResponsePacket};
    use geyserite_protocol_java::packets::ClientboundAwardStatsPacket;

    use super::*;
    use crate::translator::protocol::bedrock::BedrockModalFormResponseTranslator;
    use crate::translator::protocol::java::JavaAwardStatsTranslator;
    use crate::translator::PacketTranslator;

    #[test]
    fn numbers_have_their_unit() {
        assert_eq!(format_statistic(1_234_567, Integer), "1,234,567");
        assert_eq!(format_statistic(-100, Integer), "-100");
        assert_eq!(format_statistic(123_456, Tenths), "12,345.60");
        assert_eq!(format_statistic(50, Distance), "50 cm");
        assert_eq!(format_statistic(51, Distance), "0.51 m");
        assert_eq!(format_statistic(123_456_789, Distance), "1,234.57 km");
        assert_eq!(format_statistic(20, Time), "1.00 s");
        assert_eq!(format_statistic(620, Time), "0.52 m");
        assert_eq!(format_statistic(20 * 3600 * 24, Time), "1.00 d");
    }

    #[test]
    fn custom_statistics_have_the_ids_of_java() {
        assert_eq!(CUSTOM[0], ("leave_game", Integer));
        assert_eq!(CUSTOM[5], ("sneak_time", Time));
        assert_eq!(CUSTOM[22], ("nautilus_one_cm", Distance));
        assert_eq!(CUSTOM[25], ("damage_dealt", Tenths));
        assert_eq!(CUSTOM[61], ("sleep_in_straw_bed", Integer));
        assert_eq!(CUSTOM[77], ("interact_with_smithing_table", Integer));
    }

    #[test]
    fn items_that_place_a_block_have_its_name() {
        crate::registry::Registries::load();
        assert_eq!(item_translation_key("minecraft:stone"), "block.minecraft.stone");
        assert_eq!(item_translation_key("minecraft:redstone"), "item.minecraft.redstone");
        assert_eq!(item_translation_key("minecraft:wheat"), "item.minecraft.wheat");
        assert_eq!(item_translation_key("minecraft:stone_sword"), "item.minecraft.stone_sword");
    }

    #[tokio::test]
    async fn the_menu_leads_to_a_category_and_back() {
        crate::registry::Registries::load();
        let session = Arc::new(GeyserSession::for_test().await);
        session.set_self_ref(&session);
        session.set_upstream_initialized(true);
        let form = || {
            let packet = session.take_sent::<ModalFormRequestPacket>().pop().expect("a form");
            let form: serde_json::Value = serde_json::from_str(&packet.form_data).unwrap();
            (packet.form_id, form)
        };
        let click = |form_id, button: usize| {
            let form_data = Some(button.to_string());
            let packet = ModalFormResponsePacket { form_id, form_data, cancel_reason: None };
            BedrockModalFormResponseTranslator.translate(&session, packet);
        };

        // Without the player asking for them they are only stored
        let stick = session.java_registries().registry(JavaRegistries::ITEM).id("minecraft:stick").unwrap();
        let statistics = [
            (Custom, 23, 3),
            (Custom, 1, 1200),
            (Custom, 0, 7),
            (BreakBlock, 9, 1000),
            (PickedUpItem, stick, 6),
            (KillEntity, 32, 2),
        ];
        let statistics: HashMap<_, _> =
            statistics.map(|(category, stat_id, value)| (Statistic { category, stat_id }, value)).into();
        JavaAwardStatsTranslator.translate(&session, ClientboundAwardStatsPacket { statistics });
        assert!(session.take_sent::<ModalFormRequestPacket>().is_empty());

        session.set_waiting_for_statistics(true);
        let statistics = HashMap::from([(Statistic { category: Custom, stat_id: 23 }, 4)]);
        JavaAwardStatsTranslator.translate(&session, ClientboundAwardStatsPacket { statistics });
        let (id, menu) = form();
        assert_eq!(menu["title"], "gui.stats");
        assert_eq!(menu["buttons"].as_array().unwrap().len(), 9);
        assert_eq!(menu["buttons"][7]["text"], "stat.mobsButton - Killed");
        assert_eq!(menu["buttons"][7]["image"]["data"], "textures/items/diamond_sword");

        click(id, 0);
        let (id, general) = form();
        let lines: Vec<_> = general["content"].as_str().unwrap().split_terminator('\n').collect();
        assert_eq!(lines.len(), CUSTOM.len());
        assert_eq!(lines[0], "stat.minecraft.animals_bred: 0§7");
        assert!(lines[1].ends_with("§r"));
        for line in ["jump: 4", "leave_game: 7", "play_time: 1.00 m", "walk_one_cm: 0 cm"] {
            assert!(
                lines
                    .iter()
                    .any(|it| it.trim_end_matches(['§', '7', 'r'])
                        == format!("stat.minecraft.{line}").trim_end_matches('7')),
                "{line}"
            );
        }
        click(id, 0);
        let (id, menu) = form();
        assert_eq!(menu["title"], "gui.stats");
        click(id, 1);
        let (id, blocks) = form();
        assert_eq!(blocks["content"], "block.minecraft.dirt: 1000§7\n");
        click(id, 0);
        let (id, _) = form();
        click(id, 5);
        let (id, items) = form();
        assert_eq!(items["content"], "item.minecraft.stick: 6§7\n");
        click(id, 0);
        let (id, _) = form();
        click(id, 7);
        assert_eq!(form().1["content"], "entity.minecraft.creeper: 2§7\n");
        session.close_form();
        build_and_send_statistics_menu(&session);
        click(form().0, 8);
        assert_eq!(form().1["content"], "No statistics for this section");
    }

    /// The client only loads the images of a form after an answer and another packet.
    #[tokio::test]
    async fn images_of_forms_get_loaded() {
        use bedrock_protocol_rs::packet::{NetworkStackLatencyPacket, UpdateAttributesPacket};

        let session = Arc::new(GeyserSession::for_test().await);
        session.set_self_ref(&session);
        session.set_upstream_initialized(true);
        build_and_send_statistics_menu(&session);
        assert_eq!(session.wait_for_sent::<NetworkStackLatencyPacket>().await.timestamp, -1234567890);
        session.take_sent::<UpdateAttributesPacket>();

        session.poll_latency_ping().unwrap()(&session);
        let sent = session.wait_for_sent::<UpdateAttributesPacket>().await;
        assert_eq!(sent.attributes[0].name, "minecraft:player.level");
    }
}
