//! What the statistics look like in their forms

use std::collections::HashMap;
use std::sync::Arc;

use bedrock_protocol_rs::packet::ModalFormRequestPacket;
use geyserite_protocol_java::packets::{ClientboundAwardStatsPacket, Statistic};
use serde_json::Value;

use super::*;
use crate::translator::protocol::java::JavaAwardStatsTranslator;
use crate::translator::PacketTranslator;

async fn session() -> Arc<GeyserSession> {
    let session = Arc::new(GeyserSession::for_test().await);
    session.set_self_ref(&session);
    session.set_upstream_initialized(true);
    crate::registry::Registries::load();
    session
}

fn award(session: &GeyserSession, statistics: &[(StatisticCategory, i32, i32)]) {
    let statistics: HashMap<_, _> = statistics
        .iter()
        .map(|(category, stat_id, value)| (Statistic { category: *category, stat_id: *stat_id }, *value))
        .collect();
    JavaAwardStatsTranslator.translate(session, ClientboundAwardStatsPacket { statistics });
}

fn form(session: &GeyserSession) -> (u32, Value) {
    let form = session.take_sent::<ModalFormRequestPacket>().pop().expect("a form is open");
    (form.form_id, serde_json::from_str(&form.form_data).unwrap())
}

/// Opens a category from the menu
fn open(session: &GeyserSession, category: usize) -> (u32, Value) {
    send_menu(session);
    let (menu, _) = form(session);
    session.form_cache().handle_response(menu, Some(&category.to_string()));
    form(session)
}

#[tokio::test]
async fn the_menu_is_only_shown_when_the_player_asked_for_it() {
    let session = session().await;
    award(&session, &[]);
    assert!(session.take_sent::<ModalFormRequestPacket>().is_empty());

    session.set_waiting_for_statistics(true);
    award(&session, &[]);
    let (_, menu) = form(&session);
    assert_eq!(menu["buttons"].as_array().unwrap().len(), 9);
    assert_eq!(menu["buttons"][0]["image"]["data"], "textures/ui/World");
    assert!(menu["buttons"][1]["text"].as_str().unwrap().contains(" - "));

    award(&session, &[]);
    assert!(session.take_sent::<ModalFormRequestPacket>().is_empty());
}

#[tokio::test]
async fn all_general_statistics_are_listed_from_the_start() {
    let session = session().await;
    award(&session, &[(StatisticCategory::Custom, 23, 1234)]);
    let (id, category) = open(&session, 0);
    let content = category["content"].as_str().unwrap();
    assert_eq!(content.lines().count(), 77);
    assert!(content.lines().any(|line| line.contains(": 1,234§")), "{content}");
    let mut names: Vec<_> = content.lines().collect();
    names.sort();
    assert_eq!(names, content.lines().collect::<Vec<_>>());
    assert!(content.lines().step_by(2).all(|line| line.ends_with("§7")));
    assert!(content.lines().skip(1).step_by(2).all(|line| line.ends_with("§r")));

    // The only button leads back to the menu
    session.form_cache().handle_response(id, Some("0"));
    assert_eq!(form(&session).1["buttons"].as_array().unwrap().len(), 9);
}

#[tokio::test]
async fn blocks_items_and_mobs_have_their_names() {
    let session = session().await;
    award(
        &session,
        &[
            (StatisticCategory::BreakBlock, 9, 1234),
            (StatisticCategory::KillEntity, EntityType::AcaciaBoat as i32, 2),
            (StatisticCategory::KillEntity, 9999, 1),
        ],
    );
    let locale = session.locale();
    let dirt = MinecraftLocale::get_locale_string("block.minecraft.dirt", &locale);
    // Only the general statistics have separators
    assert_eq!(open(&session, 1).1["content"], format!("{dirt}: 1234§7\n"));

    let boat = MinecraftLocale::get_locale_string("entity.minecraft.acacia_boat", &locale);
    let mobs = open(&session, 7).1;
    let mobs = mobs["content"].as_str().unwrap();
    assert!(mobs.contains(&format!("{boat}: 2§")) && mobs.contains("entity.unregistered_sadface: 1§"), "{mobs}");

    let none = GeyserLocale::get_player_locale_string("geyser.statistics.none", &locale, &[]);
    assert_eq!(open(&session, 8).1["content"], none);
}

#[test]
fn some_items_are_named_like_their_block() {
    crate::registry::Registries::load();
    assert_eq!(item_key("minecraft:stone"), "block.minecraft.stone");
    assert_eq!(item_key("minecraft:wheat"), "item.minecraft.wheat");
    assert_eq!(item_key("minecraft:diamond_sword"), "item.minecraft.diamond_sword");
}

#[test]
fn values_have_the_unit_that_fits() {
    assert_eq!(format_value(-1_234_567, Integer), "-1,234,567");
    assert_eq!(format_value(123, Tenths), "12.30");
    assert_eq!(format_value(50, Distance), "50 cm");
    assert_eq!(format_value(51, Distance), "0.51 m");
    assert_eq!(format_value(1_234_567_89, Distance), "1,234.57 km");
    assert_eq!(format_value(20, Time), "1.00 s");
    assert_eq!(format_value(1_200, Time), "1.00 m");
    assert_eq!(format_value(72_000, Time), "1.00 h");
    assert_eq!(format_value(1_728_000, Time), "1.00 d");
}
