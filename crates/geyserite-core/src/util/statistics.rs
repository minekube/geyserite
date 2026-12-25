//! Statistics utilities
//!
//! Ported from: org/geysermc/geyser/util/StatisticsUtils.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/StatisticsUtils.java

use crate::entity::definitions::JavaEntityType;
use crate::registry::populator::block::BlockRegistryPopulator;
use crate::registry::ItemRegistries;
use crate::session::form::Form;
use crate::session::GeyserSession;
use crate::text::{GeyserLocale, MinecraftLocale};
use crate::util::entity_utils::translated_entity_name;

// Re-export StatisticCategory from the protocol crate
pub use geyserite_protocol_java::packets::StatisticCategory;

/// How the value of a statistic is written
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatisticFormat {
    Integer,
    /// The value is ten times as big
    Tenths,
    /// The value is in centimeters
    Distance,
    /// The value is in ticks
    Time,
}

/// Custom statistics enum
///
/// Matches the order of CustomStatistic in MCProtocolLib.
/// The index corresponds to the stat ID sent by the server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum CustomStatistic {
    LeaveGame = 0,
    PlayTime,
    TotalWorldTime,
    TimeSinceDeath,
    TimeSinceRest,
    SneakTime,
    WalkOneCm,
    CrouchOneCm,
    SprintOneCm,
    WalkOnWaterOneCm,
    FallOneCm,
    ClimbOneCm,
    FlyOneCm,
    WalkUnderWaterOneCm,
    MinecartOneCm,
    BoatOneCm,
    PigOneCm,
    HappyGhastOneCm,
    HorseOneCm,
    AviateOneCm,
    SwimOneCm,
    StriderOneCm,
    NautilusOneCm,
    Jump,
    Drop,
    DamageDealt,
    DamageDealtAbsorbed,
    DamageDealtResisted,
    DamageTaken,
    DamageBlockedByShield,
    DamageAbsorbed,
    DamageResisted,
    Deaths,
    MobKills,
    AnimalsBred,
    PlayerKills,
    FishCaught,
    TalkedToVillager,
    TradedWithVillager,
    EatCakeSlice,
    FillCauldron,
    UseCauldron,
    CleanArmor,
    CleanBanner,
    CleanShulkerBox,
    InteractWithBrewingstand,
    InteractWithBeacon,
    InspectDropper,
    InspectHopper,
    InspectDispenser,
    PlayNoteblock,
    TuneNoteblock,
    PotFlower,
    TriggerTrappedChest,
    OpenEnderchest,
    EnchantItem,
    PlayRecord,
    InteractWithFurnace,
    InteractWithCraftingTable,
    OpenChest,
    SleepInBed,
    OpenShulkerBox,
    OpenBarrel,
    InteractWithBlastFurnace,
    InteractWithSmoker,
    InteractWithLectern,
    InteractWithCampfire,
    InteractWithCartographyTable,
    InteractWithLoom,
    InteractWithStonecutter,
    BellRing,
    RaidTrigger,
    RaidWin,
    InteractWithAnvil,
    InteractWithGrindstone,
    TargetHit,
    InteractWithSmithingTable,
}

impl CustomStatistic {
    /// Get a custom statistic from its ID
    pub fn from_id(id: i32) -> Option<Self> {
        if id < 0 || id > Self::InteractWithSmithingTable as i32 {
            return None;
        }
        // Safe because we validated the range
        Some(unsafe { std::mem::transmute::<u32, Self>(id as u32) })
    }

    /// Get the Minecraft translation key for this statistic
    pub fn translation_key(&self) -> &'static str {
        match self {
            Self::LeaveGame => "stat.minecraft.leave_game",
            Self::PlayTime => "stat.minecraft.play_time",
            Self::TotalWorldTime => "stat.minecraft.total_world_time",
            Self::TimeSinceDeath => "stat.minecraft.time_since_death",
            Self::TimeSinceRest => "stat.minecraft.time_since_rest",
            Self::SneakTime => "stat.minecraft.sneak_time",
            Self::WalkOneCm => "stat.minecraft.walk_one_cm",
            Self::CrouchOneCm => "stat.minecraft.crouch_one_cm",
            Self::SprintOneCm => "stat.minecraft.sprint_one_cm",
            Self::WalkOnWaterOneCm => "stat.minecraft.walk_on_water_one_cm",
            Self::FallOneCm => "stat.minecraft.fall_one_cm",
            Self::ClimbOneCm => "stat.minecraft.climb_one_cm",
            Self::FlyOneCm => "stat.minecraft.fly_one_cm",
            Self::WalkUnderWaterOneCm => "stat.minecraft.walk_under_water_one_cm",
            Self::MinecartOneCm => "stat.minecraft.minecart_one_cm",
            Self::BoatOneCm => "stat.minecraft.boat_one_cm",
            Self::PigOneCm => "stat.minecraft.pig_one_cm",
            Self::HappyGhastOneCm => "stat.minecraft.happy_ghast_one_cm",
            Self::HorseOneCm => "stat.minecraft.horse_one_cm",
            Self::AviateOneCm => "stat.minecraft.aviate_one_cm",
            Self::SwimOneCm => "stat.minecraft.swim_one_cm",
            Self::StriderOneCm => "stat.minecraft.strider_one_cm",
            Self::NautilusOneCm => "stat.minecraft.nautilus_one_cm",
            Self::Jump => "stat.minecraft.jump",
            Self::Drop => "stat.minecraft.drop",
            Self::DamageDealt => "stat.minecraft.damage_dealt",
            Self::DamageDealtAbsorbed => "stat.minecraft.damage_dealt_absorbed",
            Self::DamageDealtResisted => "stat.minecraft.damage_dealt_resisted",
            Self::DamageTaken => "stat.minecraft.damage_taken",
            Self::DamageBlockedByShield => "stat.minecraft.damage_blocked_by_shield",
            Self::DamageAbsorbed => "stat.minecraft.damage_absorbed",
            Self::DamageResisted => "stat.minecraft.damage_resisted",
            Self::Deaths => "stat.minecraft.deaths",
            Self::MobKills => "stat.minecraft.mob_kills",
            Self::AnimalsBred => "stat.minecraft.animals_bred",
            Self::PlayerKills => "stat.minecraft.player_kills",
            Self::FishCaught => "stat.minecraft.fish_caught",
            Self::TalkedToVillager => "stat.minecraft.talked_to_villager",
            Self::TradedWithVillager => "stat.minecraft.traded_with_villager",
            Self::EatCakeSlice => "stat.minecraft.eat_cake_slice",
            Self::FillCauldron => "stat.minecraft.fill_cauldron",
            Self::UseCauldron => "stat.minecraft.use_cauldron",
            Self::CleanArmor => "stat.minecraft.clean_armor",
            Self::CleanBanner => "stat.minecraft.clean_banner",
            Self::CleanShulkerBox => "stat.minecraft.clean_shulker_box",
            Self::InteractWithBrewingstand => "stat.minecraft.interact_with_brewingstand",
            Self::InteractWithBeacon => "stat.minecraft.interact_with_beacon",
            Self::InspectDropper => "stat.minecraft.inspect_dropper",
            Self::InspectHopper => "stat.minecraft.inspect_hopper",
            Self::InspectDispenser => "stat.minecraft.inspect_dispenser",
            Self::PlayNoteblock => "stat.minecraft.play_noteblock",
            Self::TuneNoteblock => "stat.minecraft.tune_noteblock",
            Self::PotFlower => "stat.minecraft.pot_flower",
            Self::TriggerTrappedChest => "stat.minecraft.trigger_trapped_chest",
            Self::OpenEnderchest => "stat.minecraft.open_enderchest",
            Self::EnchantItem => "stat.minecraft.enchant_item",
            Self::PlayRecord => "stat.minecraft.play_record",
            Self::InteractWithFurnace => "stat.minecraft.interact_with_furnace",
            Self::InteractWithCraftingTable => "stat.minecraft.interact_with_crafting_table",
            Self::OpenChest => "stat.minecraft.open_chest",
            Self::SleepInBed => "stat.minecraft.sleep_in_bed",
            Self::OpenShulkerBox => "stat.minecraft.open_shulker_box",
            Self::OpenBarrel => "stat.minecraft.open_barrel",
            Self::InteractWithBlastFurnace => "stat.minecraft.interact_with_blast_furnace",
            Self::InteractWithSmoker => "stat.minecraft.interact_with_smoker",
            Self::InteractWithLectern => "stat.minecraft.interact_with_lectern",
            Self::InteractWithCampfire => "stat.minecraft.interact_with_campfire",
            Self::InteractWithCartographyTable => "stat.minecraft.interact_with_cartography_table",
            Self::InteractWithLoom => "stat.minecraft.interact_with_loom",
            Self::InteractWithStonecutter => "stat.minecraft.interact_with_stonecutter",
            Self::BellRing => "stat.minecraft.bell_ring",
            Self::RaidTrigger => "stat.minecraft.raid_trigger",
            Self::RaidWin => "stat.minecraft.raid_win",
            Self::InteractWithAnvil => "stat.minecraft.interact_with_anvil",
            Self::InteractWithGrindstone => "stat.minecraft.interact_with_grindstone",
            Self::TargetHit => "stat.minecraft.target_hit",
            Self::InteractWithSmithingTable => "stat.minecraft.interact_with_smithing_table",
        }
    }

    /// Get the format type for this statistic
    pub fn format(&self) -> StatisticFormat {
        match self {
            Self::PlayTime
            | Self::TotalWorldTime
            | Self::TimeSinceDeath
            | Self::TimeSinceRest
            | Self::SneakTime => StatisticFormat::Time,
            Self::WalkOneCm
            | Self::CrouchOneCm
            | Self::SprintOneCm
            | Self::WalkOnWaterOneCm
            | Self::FallOneCm
            | Self::ClimbOneCm
            | Self::FlyOneCm
            | Self::WalkUnderWaterOneCm
            | Self::MinecartOneCm
            | Self::BoatOneCm
            | Self::PigOneCm
            | Self::HappyGhastOneCm
            | Self::HorseOneCm
            | Self::AviateOneCm
            | Self::SwimOneCm
            | Self::StriderOneCm
            | Self::NautilusOneCm => StatisticFormat::Distance,
            Self::DamageDealt
            | Self::DamageDealtAbsorbed
            | Self::DamageDealtResisted
            | Self::DamageTaken
            | Self::DamageBlockedByShield
            | Self::DamageAbsorbed
            | Self::DamageResisted => StatisticFormat::Tenths,
            _ => StatisticFormat::Integer,
        }
    }
}

/// Ported from: org/geysermc/geyser/util/StatisticFormatters.java
fn format_statistic(value: i32, format: StatisticFormat) -> String {
    match format {
        StatisticFormat::Integer => group_digits(&value.to_string()),
        StatisticFormat::Tenths => format_decimal(f64::from(value) / 10.0),
        StatisticFormat::Distance => format_distance(value),
        StatisticFormat::Time => format_time(value),
    }
}

fn format_decimal(value: f64) -> String {
    group_digits(&format!("{value:.2}"))
}

/// Puts a comma between every three digits of the part before the point
fn group_digits(number: &str) -> String {
    let end = number.find('.').unwrap_or(number.len());
    let mut grouped = String::new();
    for (index, digit) in number.char_indices() {
        if index > 0 && index < end && (end - index) % 3 == 0 && !grouped.ends_with('-') {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    grouped
}

fn format_distance(centimeters: i32) -> String {
    let meters = f64::from(centimeters) / 100.0;
    let kilometers = meters / 1000.0;
    if kilometers > 0.5 {
        format!("{} km", format_decimal(kilometers))
    } else if meters > 0.5 {
        format!("{} m", format_decimal(meters))
    } else {
        format!("{centimeters} cm")
    }
}

fn format_time(ticks: i32) -> String {
    let seconds = f64::from(ticks) / 20.0;
    let minutes = seconds / 60.0;
    let hours = minutes / 60.0;
    let days = hours / 24.0;
    let years = days / 365.0;
    for (value, unit) in [(years, "y"), (days, "d"), (hours, "h"), (minutes, "m")] {
        if value > 0.5 {
            return format!("{} {unit}", format_decimal(value));
        }
    }
    format!("{} s", format_decimal(seconds))
}

/// The categories with the names and images of their buttons
const CATEGORIES: [(StatisticCategory, &str, &str); 9] = [
    (StatisticCategory::Custom, "stat.generalButton", "textures/ui/World"),
    (StatisticCategory::BreakBlock, "stat.itemsButton - stat_type.minecraft.mined", "textures/items/iron_pickaxe"),
    (StatisticCategory::BreakItem, "stat.itemsButton - stat_type.minecraft.broken", "textures/items/record_11"),
    (
        StatisticCategory::CraftItem,
        "stat.itemsButton - stat_type.minecraft.crafted",
        "textures/blocks/crafting_table_side",
    ),
    (StatisticCategory::UseItem, "stat.itemsButton - stat_type.minecraft.used", "textures/ui/Wrenches1"),
    (StatisticCategory::PickedUpItem, "stat.itemsButton - stat_type.minecraft.picked_up", "textures/blocks/chest_front"),
    (StatisticCategory::DropItem, "stat.itemsButton - stat_type.minecraft.dropped", "textures/ui/trash_default"),
    (StatisticCategory::KillEntity, "stat.mobsButton - geyser.statistics.killed", "textures/items/diamond_sword"),
    (
        StatisticCategory::KilledByEntity,
        "stat.mobsButton - geyser.statistics.killed_by",
        "textures/ui/wither_heart_flash",
    ),
];

pub fn build_and_send_statistics_menu(session: &GeyserSession) {
    let mut form = Form::simple("gui.stats").translated(translate, &session.locale());
    for (_, title, image) in CATEGORIES {
        form = form.image_button(title, image);
    }
    session.send_form(form.on_button(|session, button| {
        if let Some(button) = button {
            let (category, title, _) = CATEGORIES[button];
            show_category(session, category, title);
        }
    }));
}

fn show_category(session: &GeyserSession, category: StatisticCategory, title: &str) {
    let locale = session.locale();
    let mut lines: Vec<String> = session
        .get_all_statistics()
        .into_iter()
        .filter(|((statistic, _), _)| *statistic == category)
        .filter_map(|((_, id), value)| describe(category, id, value, &locale))
        .collect();
    lines.sort();

    let mut content = String::new();
    for (index, line) in lines.iter().enumerate() {
        content += line;
        // Every other line is gray
        content += if index % 2 == 0 { "§7\n" } else { "§r\n" };
    }
    if content.is_empty() {
        content = "geyser.statistics.none".to_string();
    }
    let form = Form::simple(title)
        .translated(translate, &locale)
        .content(&content)
        .image_button("gui.back", "textures/gui/newgui/undo");
    session.send_form(form.on_button(|session, button| {
        if button.is_some() {
            build_and_send_statistics_menu(session);
        }
    }));
}

/// The line for a statistic, `None` if it isn't known what it is about
fn describe(category: StatisticCategory, id: i32, value: i32, locale: &str) -> Option<String> {
    let name = match category {
        StatisticCategory::Custom => {
            let statistic = CustomStatistic::from_id(id)?;
            let name = translate(statistic.translation_key(), locale);
            return Some(format!("{name}: {}", format_statistic(value, statistic.format())));
        }
        StatisticCategory::BreakBlock => {
            let identifier = BlockRegistryPopulator::java_block_identifiers().get(usize::try_from(id).ok()?)?;
            translate(&format!("block.minecraft.{}", identifier.trim_start_matches("minecraft:")), locale)
        }
        StatisticCategory::BreakItem
        | StatisticCategory::CraftItem
        | StatisticCategory::UseItem
        | StatisticCategory::PickedUpItem
        | StatisticCategory::DropItem => {
            let items = ItemRegistries::java_items();
            let item = items.get(usize::try_from(id).ok()?)?;
            let kind = if item.is_block { "block" } else { "item" };
            translate(&format!("{kind}.{}", item.java_identifier.replace(':', ".")), locale)
        }
        StatisticCategory::KillEntity | StatisticCategory::KilledByEntity => match JavaEntityType::from_id(id) {
            Some(entity) => translated_entity_name(entity, locale),
            None => "entity.unregistered_sadface".to_string(),
        },
    };
    Some(format!("{name}: {value}"))
}

/// Translates keys that are separated by ` - `
fn translate(keys: &str, locale: &str) -> String {
    let translated: Vec<_> = keys
        .split(" - ")
        .map(|key| {
            if key.starts_with("geyser.") {
                GeyserLocale::get_player_locale_string(key, locale, &[])
            } else {
                MinecraftLocale::get_locale_string(key, locale)
            }
        })
        .collect();
    translated.join(" - ")
}

#[cfg(test)]
mod tests {
    use bedrock_protocol_rs::packet::{ModalFormRequestPacket, ModalFormResponsePacket};

    use super::*;

    #[test]
    fn digits_are_grouped() {
        assert_eq!(group_digits("123"), "123");
        assert_eq!(group_digits("1000000"), "1,000,000");
        assert_eq!(group_digits("-100000"), "-100,000");
        assert_eq!(format_decimal(1234.5), "1,234.50");
    }

    #[test]
    fn test_format_distance() {
        assert_eq!(format_distance(50), "50 cm");
        assert_eq!(format_distance(100), "1.00 m");
        assert_eq!(format_distance(100000), "1.00 km");
    }

    #[test]
    fn test_format_time() {
        assert_eq!(format_time(20), "1.00 s");
        assert_eq!(format_time(1200), "1.00 m");
        assert_eq!(format_time(72000), "1.00 h");
    }

    #[test]
    fn test_format_statistic() {
        assert_eq!(format_statistic(1000, StatisticFormat::Integer), "1,000");
        assert_eq!(format_statistic(100, StatisticFormat::Tenths), "10.00");
    }

    #[test]
    fn test_custom_statistic_from_id() {
        assert_eq!(
            CustomStatistic::from_id(0),
            Some(CustomStatistic::LeaveGame)
        );
        assert_eq!(CustomStatistic::from_id(23), Some(CustomStatistic::Jump));
        assert_eq!(CustomStatistic::from_id(24), Some(CustomStatistic::Drop));
        assert_eq!(CustomStatistic::from_id(-1), None);
        assert_eq!(CustomStatistic::from_id(1000), None);
    }

    #[test]
    fn test_custom_statistic_translation_key() {
        assert_eq!(
            CustomStatistic::Jump.translation_key(),
            "stat.minecraft.jump"
        );
        assert_eq!(
            CustomStatistic::PlayTime.translation_key(),
            "stat.minecraft.play_time"
        );
        assert_eq!(
            CustomStatistic::WalkOneCm.translation_key(),
            "stat.minecraft.walk_one_cm"
        );
    }

    #[test]
    fn test_custom_statistic_format() {
        assert_eq!(CustomStatistic::Jump.format(), StatisticFormat::Integer);
        assert_eq!(CustomStatistic::PlayTime.format(), StatisticFormat::Time);
        assert_eq!(
            CustomStatistic::WalkOneCm.format(),
            StatisticFormat::Distance
        );
        assert_eq!(
            CustomStatistic::DamageDealt.format(),
            StatisticFormat::Tenths
        );
    }

    #[test]
    fn what_a_statistic_is_about_is_named() {
        crate::registry::Registries::load();
        let describe = |category, id| describe(category, id, 7, "en_US");
        // The ID of the block, not the one of its first state
        assert!(describe(StatisticCategory::BreakBlock, 9).unwrap().ends_with(": 7"));
        assert_ne!(describe(StatisticCategory::BreakBlock, 9), describe(StatisticCategory::BreakBlock, 10));
        assert_eq!(describe(StatisticCategory::BreakBlock, -1), None);
        assert_eq!(describe(StatisticCategory::UseItem, 9_999_999), None);
        assert_eq!(describe(StatisticCategory::Custom, 9999), None);
        let unknown = "entity.unregistered_sadface: 7".to_string();
        assert_eq!(describe(StatisticCategory::KilledByEntity, 9999), Some(unknown));
    }

    #[tokio::test]
    async fn the_player_opens_a_category_and_goes_back() {
        let session = GeyserSession::shared_for_test().await;
        session.set_upstream_initialized(true);
        let jumps = (StatisticCategory::Custom, CustomStatistic::Jump as i32);
        let walked = (StatisticCategory::Custom, CustomStatistic::WalkOneCm as i32);
        session.update_statistics([(jumps, 1500), (walked, 250)].into());

        let click = |button: &str| {
            let form = session.take_sent::<ModalFormRequestPacket>().pop().unwrap();
            let packet = ModalFormResponsePacket {
                form_id: form.form_id,
                form_data: Some(button.to_string()),
                cancel_reason: None,
            };
            session.form_cache().handle_response(&session, &packet);
            form.form_data
        };
        build_and_send_statistics_menu(&session);
        assert_eq!(click("0").matches("\"image\"").count(), 9);
        let content = click("0");
        assert!(content.contains(": 1,500§7\\n") && content.contains(": 2.50 m§r\\n"), "{content}");
        assert_eq!(click("1").matches("\"image\"").count(), 9);
        GeyserLocale::load_bundled("en_US");
        assert!(!click("0").contains("geyser.statistics.none"));
    }
}
