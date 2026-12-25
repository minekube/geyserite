//! Statistics utilities
//!
//! Ported from: org/geysermc/geyser/util/StatisticsUtils.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/StatisticsUtils.java
//!
//! Provides form-based statistics display for Bedrock clients.

use crate::entity::definitions::{JavaEntityType, ENTITY_DEFINITIONS};
use crate::registry::populator::block::BlockRegistryPopulator;
use crate::registry::ItemRegistries;
use crate::session::cache::FormResponse;
use crate::session::{FormButton, GeyserSession};

// Re-export StatisticCategory from the protocol crate
pub use geyserite_protocol_java::packets::StatisticCategory;

/// Statistics formatter types
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatisticFormat {
    /// Plain integer
    Integer,
    /// Divide by 10 for tenths
    Tenths,
    /// Distance in centimeters (convert to m/km)
    Distance,
    /// Time in ticks (convert to seconds/minutes/hours/days/years)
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
    SleepInStrawBed,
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
            Self::SleepInStrawBed => "stat.minecraft.sleep_in_straw_bed",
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

/// Format a statistic value according to its format type
pub fn format_statistic(value: i32, format: StatisticFormat) -> String {
    match format {
        StatisticFormat::Integer => format_with_commas(value),
        StatisticFormat::Tenths => format!("{:.2}", value as f64 / 10.0),
        StatisticFormat::Distance => format_distance(value),
        StatisticFormat::Time => format_time(value),
    }
}

/// Format a number with thousands separators
fn format_with_commas(value: i32) -> String {
    let s = value.to_string();
    let mut result = String::with_capacity(s.len() + s.len() / 3);
    let chars: Vec<char> = s.chars().collect();
    let len = chars.len();

    for (i, c) in chars.into_iter().enumerate() {
        if i > 0 && (len - i) % 3 == 0 && i != len - 1 {
            result.push(',');
        }
        result.push(c);
    }

    result
}

/// Format distance (input is in centimeters)
fn format_distance(centimeters: i32) -> String {
    let meters = centimeters as f64 / 100.0;
    let kilometers = meters / 1000.0;

    if kilometers > 0.5 {
        format!("{:.2} km", kilometers)
    } else if meters > 0.5 {
        format!("{:.2} m", meters)
    } else {
        format!("{} cm", centimeters)
    }
}

/// Format time (input is in ticks, 20 ticks = 1 second)
fn format_time(ticks: i32) -> String {
    let seconds = ticks as f64 / 20.0;
    let minutes = seconds / 60.0;
    let hours = minutes / 60.0;
    let days = hours / 24.0;
    let years = days / 365.0;

    if years > 0.5 {
        format!("{:.2} y", years)
    } else if days > 0.5 {
        format!("{:.2} d", days)
    } else if hours > 0.5 {
        format!("{:.2} h", hours)
    } else if minutes > 0.5 {
        format!("{:.2} m", minutes)
    } else {
        format!("{:.2} s", seconds)
    }
}

/// Build and send the main statistics menu to the session
///
/// This creates a SimpleForm with buttons for each statistics category.
/// Based on Java's StatisticsUtils.buildAndSendStatisticsMenu().
pub fn build_and_send_statistics_menu(session: &GeyserSession) {
    let buttons = vec![
        FormButton::with_path_image("General", "textures/ui/World"),
        FormButton::with_path_image("Blocks Mined", "textures/items/iron_pickaxe"),
        FormButton::with_path_image("Items Broken", "textures/items/record_11"),
        FormButton::with_path_image("Items Crafted", "textures/blocks/crafting_table_side"),
        FormButton::with_path_image("Items Used", "textures/ui/Wrenches1"),
        FormButton::with_path_image("Items Picked Up", "textures/blocks/chest_front"),
        FormButton::with_path_image("Items Dropped", "textures/ui/trash_default"),
        FormButton::with_path_image("Mobs Killed", "textures/items/diamond_sword"),
        FormButton::with_path_image("Killed By", "textures/ui/wither_heart_flash"),
    ];

    // Get an Arc to the session so we can use it in the callback
    if let Some(session_arc) = session.get_arc() {
        let handler: Box<dyn Fn(FormResponse) + Send + Sync> = Box::new(move |response| {
            if let FormResponse::SimpleButton(button_index) = response {
                // Show the category stats when a button is clicked
                build_and_send_category_stats(&session_arc, button_index);
            }
        });

        session.send_simple_form_with_handler(
            "Statistics",
            "Select a category:",
            &buttons,
            Some(handler),
        );
    } else {
        // Fallback if session Arc not available
        session.send_simple_form("Statistics", "Select a category:", &buttons);
    }

    tracing::debug!("Sent statistics menu to player");
}

/// Build and send statistics for a specific category
///
/// Based on Java's StatisticsUtils which builds content for each category.
pub fn build_and_send_category_stats(session: &GeyserSession, category_index: i32) {
    let category = match category_index {
        0 => Some(StatisticCategory::Custom),
        1 => Some(StatisticCategory::BreakBlock), // Blocks mined
        2 => Some(StatisticCategory::BreakItem),  // Items broken
        3 => Some(StatisticCategory::CraftItem),  // Items crafted
        4 => Some(StatisticCategory::UseItem),    // Items used
        5 => Some(StatisticCategory::PickedUpItem), // Items picked up
        6 => Some(StatisticCategory::DropItem),   // Items dropped
        7 => Some(StatisticCategory::KillEntity), // Mobs killed
        8 => Some(StatisticCategory::KilledByEntity), // Killed by
        _ => None,
    };

    let title = match category_index {
        0 => "General Statistics",
        1 => "Blocks Mined",
        2 => "Items Broken",
        3 => "Items Crafted",
        4 => "Items Used",
        5 => "Items Picked Up",
        6 => "Items Dropped",
        7 => "Mobs Killed",
        8 => "Killed By",
        _ => "Statistics",
    };

    // Build content from statistics
    let mut content = String::new();
    let stats = session.get_all_statistics();

    if let Some(cat) = category {
        let mut entries: Vec<(i32, i32)> = stats
            .iter()
            .filter(|((c, _), _)| *c == cat)
            .map(|((_, id), value)| (*id, *value))
            .collect();

        // Sort by value descending
        entries.sort_by(|a, b| b.1.cmp(&a.1));

        if entries.is_empty() {
            content.push_str("No statistics in this category yet.");
        } else {
            for (i, (stat_id, value)) in entries.iter().enumerate() {
                // Format: alternating gray/white for readability
                let color = if i % 2 == 0 { "§7" } else { "§r" };

                // Get the stat name and format based on category
                let (stat_name, format) = get_stat_name_and_format(cat, *stat_id);
                let formatted_value = format_statistic(*value, format);

                content.push_str(&format!("{}{}: {}\n", color, stat_name, formatted_value));
            }
        }
    } else {
        content.push_str("Invalid category");
    }

    // Send a form with the content and a back button
    let buttons = vec![FormButton::with_path_image(
        "Back",
        "textures/gui/newgui/undo",
    )];

    // Get an Arc to the session so we can use it in the callback
    if let Some(session_arc) = session.get_arc() {
        let handler: Box<dyn Fn(FormResponse) + Send + Sync> = Box::new(move |response| {
            if let FormResponse::SimpleButton(_) = response {
                // "Back" button clicked - return to main statistics menu
                build_and_send_statistics_menu(&session_arc);
            }
        });

        session.send_simple_form_with_handler(title, &content, &buttons, Some(handler));
    } else {
        // Fallback if session Arc not available
        session.send_simple_form(title, &content, &buttons);
    }
}

/// Get the stat name and format for a given category and stat ID
///
/// For custom stats, we look up the CustomStatistic enum.
/// For item/block stats, we look up from BlockRegistryPopulator/ItemRegistries.
/// For entity stats, we look up from EntityDefinitions.
fn get_stat_name_and_format(
    category: StatisticCategory,
    stat_id: i32,
) -> (String, StatisticFormat) {
    match category {
        StatisticCategory::Custom => {
            // Look up the custom statistic by ID
            if let Some(stat) = CustomStatistic::from_id(stat_id) {
                // Return the translation key and appropriate format
                (stat.translation_key().to_string(), stat.format())
            } else {
                (format!("stat.custom.{}", stat_id), StatisticFormat::Integer)
            }
        }
        StatisticCategory::BreakBlock => {
            // Block mined - look up its identifier
            // Translation key format: block.minecraft.<block_name>
            let name = get_block_name(stat_id).unwrap_or_else(|| format!("block.id.{}", stat_id));
            (name, StatisticFormat::Integer)
        }
        StatisticCategory::BreakItem
        | StatisticCategory::CraftItem
        | StatisticCategory::UseItem
        | StatisticCategory::PickedUpItem
        | StatisticCategory::DropItem => {
            // Item stats - look up from ItemRegistries
            // Translation key format: item.minecraft.<item_name>
            let name = get_item_name(stat_id).unwrap_or_else(|| format!("item.id.{}", stat_id));
            (name, StatisticFormat::Integer)
        }
        StatisticCategory::KillEntity | StatisticCategory::KilledByEntity => {
            // Entity stats - look up from EntityDefinitions
            // Translation key format: entity.minecraft.<entity_name>
            let name = get_entity_name(stat_id).unwrap_or_else(|| format!("entity.id.{}", stat_id));
            (name, StatisticFormat::Integer)
        }
    }
}

/// Get the translation key for a block by its Java block state ID
///
/// Returns the translation key like "block.minecraft.stone" or None if not found.
fn get_block_name(java_id: i32) -> Option<String> {
    let identifier = BlockRegistryPopulator::java_block_identifiers()
        .get(usize::try_from(java_id).ok()?)?;
    Some(match identifier.strip_prefix("minecraft:") {
        Some(name) => format!("block.minecraft.{name}"),
        None => format!("block.{}", identifier.replace(':', ".")),
    })
}

/// Get the translation key for an item by its Java item ID
///
/// Returns the translation key like "item.minecraft.diamond_sword" or None if not found.
fn get_item_name(java_id: i32) -> Option<String> {
    // Try to get the item mapping from the registry (list registry indexed by ID)
    let java_items = ItemRegistries::java_items();
    if let Some(item) = java_items.get(java_id as usize) {
        // Item identifier is like "minecraft:diamond_sword"
        let identifier = &item.java_identifier;
        if let Some(name) = identifier.strip_prefix("minecraft:") {
            // Items can be either item.minecraft.X or block.minecraft.X for block items
            if item.is_block {
                return Some(format!("block.minecraft.{}", name));
            } else {
                return Some(format!("item.minecraft.{}", name));
            }
        }
        // Handle non-minecraft namespace items
        return Some(format!("item.{}", identifier.replace(':', ".")));
    }
    None
}

/// Get the translation key for an entity by its Java entity type ID
///
/// Returns the translation key like "entity.minecraft.creeper" or None if not found.
fn get_entity_name(entity_type_id: i32) -> Option<String> {
    // Try to get entity definition from EntityDefinitions
    if let Some(entity_type) = JavaEntityType::from_id(entity_type_id) {
        if let Some(definition) = ENTITY_DEFINITIONS.get(entity_type) {
            // Entity identifier is like "minecraft:creeper", convert to "entity.minecraft.creeper"
            let identifier = definition.identifier;
            if let Some(name) = identifier.strip_prefix("minecraft:") {
                return Some(format!("entity.minecraft.{}", name));
            }
            // Handle non-minecraft namespace entities
            return Some(format!("entity.{}", identifier.replace(':', ".")));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_with_commas() {
        assert_eq!(format_with_commas(1000), "1,000");
        assert_eq!(format_with_commas(1000000), "1,000,000");
        assert_eq!(format_with_commas(123), "123");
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
    fn custom_statistics_have_the_ids_of_java_26_4() {
        assert_eq!(CustomStatistic::from_id(60), Some(CustomStatistic::SleepInBed));
        assert_eq!(CustomStatistic::from_id(61), Some(CustomStatistic::SleepInStrawBed));
        assert_eq!(CustomStatistic::from_id(77), Some(CustomStatistic::InteractWithSmithingTable));
        assert_eq!(CustomStatistic::from_id(78), None);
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
    fn test_get_stat_name_and_format() {
        // Custom stat
        let (name, format) = get_stat_name_and_format(StatisticCategory::Custom, 23);
        assert_eq!(name, "stat.minecraft.jump");
        assert_eq!(format, StatisticFormat::Integer);

        // Unknown custom stat
        let (name, format) = get_stat_name_and_format(StatisticCategory::Custom, 9999);
        assert_eq!(name, "stat.custom.9999");
        assert_eq!(format, StatisticFormat::Integer);

        // Unknown block stat. Other tests may load the registry, so the ID is one it never has
        let (name, format) = get_stat_name_and_format(StatisticCategory::BreakBlock, 9_999_999);
        assert_eq!(name, "block.id.9999999");
        assert_eq!(format, StatisticFormat::Integer);

        // Unknown item stat
        let (name, format) = get_stat_name_and_format(StatisticCategory::CraftItem, 9_999_999);
        assert_eq!(name, "item.id.9999999");
        assert_eq!(format, StatisticFormat::Integer);

        // Entity stat - uses ENTITY_DEFINITIONS which is always populated.
        // Protocol ID 32 = Creeper.
        let (name, format) = get_stat_name_and_format(StatisticCategory::KillEntity, 32);
        assert_eq!(name, "entity.minecraft.creeper");
        assert_eq!(format, StatisticFormat::Integer);

        // Unknown entity stat
        let (name, format) = get_stat_name_and_format(StatisticCategory::KilledByEntity, 9999);
        assert_eq!(name, "entity.id.9999");
        assert_eq!(format, StatisticFormat::Integer);
    }

    #[test]
    fn test_get_entity_name() {
        // Known entity: Zombie (protocol ID 151 after the 26.2 Sulfur Cube insertion)
        assert_eq!(
            get_entity_name(151),
            Some("entity.minecraft.zombie".to_string())
        );

        // Known entity: Creeper (protocol ID 32)
        assert_eq!(
            get_entity_name(32),
            Some("entity.minecraft.creeper".to_string())
        );

        // Known entity: Skeleton (protocol ID 115)
        assert_eq!(
            get_entity_name(115),
            Some("entity.minecraft.skeleton".to_string())
        );

        // ZombieNautilus (protocol ID 153) is now mapped to a real Bedrock entity
        // (minecraft:zombie_nautilus) - see entity/definitions.rs.
        assert_eq!(
            get_entity_name(153),
            Some("entity.minecraft.zombie_nautilus".to_string())
        );

        // Unknown entity
        assert_eq!(get_entity_name(9999), None);
    }

    #[test]
    fn test_get_block_name() {
        crate::registry::Registries::load();
        // The id of a block, not of one of its states: 8 is grass_block, whose first state is 8
        // too, but dirt is block 9 and state 10
        assert_eq!(get_block_name(9), Some("block.minecraft.dirt".to_string()));
        assert_eq!(get_block_name(-1), None);
        assert_eq!(get_block_name(9_999_999), None);
    }

    #[test]
    fn test_get_item_name_fallback() {
        assert_eq!(get_item_name(9_999_999), None);
    }
}
