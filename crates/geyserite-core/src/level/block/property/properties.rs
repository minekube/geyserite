//! Block property constants
//!
//! Ported from: org/geysermc/geyser/level/block/property/Properties.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/property/Properties.java

use super::{BasicEnumProperty, BooleanProperty, ChestType, EnumProperty, FrontAndTop, IntegerProperty};
use crate::level::physics::{Axis, Direction};
use once_cell::sync::Lazy;

// Boolean properties
pub static ATTACHED: Lazy<BooleanProperty> = Lazy::new(|| BooleanProperty::create("attached"));
pub static BERRIES: Lazy<BooleanProperty> = Lazy::new(|| BooleanProperty::create("berries"));
pub static BLOOM: Lazy<BooleanProperty> = Lazy::new(|| BooleanProperty::create("bloom"));
pub static BOTTOM: Lazy<BooleanProperty> = Lazy::new(|| BooleanProperty::create("bottom"));
pub static CAN_SUMMON: Lazy<BooleanProperty> = Lazy::new(|| BooleanProperty::create("can_summon"));
pub static CONDITIONAL: Lazy<BooleanProperty> = Lazy::new(|| BooleanProperty::create("conditional"));
pub static DISARMED: Lazy<BooleanProperty> = Lazy::new(|| BooleanProperty::create("disarmed"));
pub static DRAG: Lazy<BooleanProperty> = Lazy::new(|| BooleanProperty::create("drag"));
pub static ENABLED: Lazy<BooleanProperty> = Lazy::new(|| BooleanProperty::create("enabled"));
pub static EXTENDED: Lazy<BooleanProperty> = Lazy::new(|| BooleanProperty::create("extended"));
pub static EYE: Lazy<BooleanProperty> = Lazy::new(|| BooleanProperty::create("eye"));
pub static HANGING: Lazy<BooleanProperty> = Lazy::new(|| BooleanProperty::create("hanging"));
pub static HAS_BOTTLE_0: Lazy<BooleanProperty> = Lazy::new(|| BooleanProperty::create("has_bottle_0"));
pub static HAS_BOTTLE_1: Lazy<BooleanProperty> = Lazy::new(|| BooleanProperty::create("has_bottle_1"));
pub static HAS_BOTTLE_2: Lazy<BooleanProperty> = Lazy::new(|| BooleanProperty::create("has_bottle_2"));
pub static HAS_RECORD: Lazy<BooleanProperty> = Lazy::new(|| BooleanProperty::create("has_record"));
pub static HAS_BOOK: Lazy<BooleanProperty> = Lazy::new(|| BooleanProperty::create("has_book"));
pub static INVERTED: Lazy<BooleanProperty> = Lazy::new(|| BooleanProperty::create("inverted"));
pub static IN_WALL: Lazy<BooleanProperty> = Lazy::new(|| BooleanProperty::create("in_wall"));
pub static LIT: Lazy<BooleanProperty> = Lazy::new(|| BooleanProperty::create("lit"));
pub static LOCKED: Lazy<BooleanProperty> = Lazy::new(|| BooleanProperty::create("locked"));
pub static NATURAL: Lazy<BooleanProperty> = Lazy::new(|| BooleanProperty::create("natural"));
pub static OCCUPIED: Lazy<BooleanProperty> = Lazy::new(|| BooleanProperty::create("occupied"));
pub static OPEN: Lazy<BooleanProperty> = Lazy::new(|| BooleanProperty::create("open"));
pub static PERSISTENT: Lazy<BooleanProperty> = Lazy::new(|| BooleanProperty::create("persistent"));
pub static PLAYLIST_MODE: Lazy<BooleanProperty> = Lazy::new(|| BooleanProperty::create("playlist_mode"));
pub static POWERED: Lazy<BooleanProperty> = Lazy::new(|| BooleanProperty::create("powered"));
pub static SHORT: Lazy<BooleanProperty> = Lazy::new(|| BooleanProperty::create("short"));
pub static SHRIEKING: Lazy<BooleanProperty> = Lazy::new(|| BooleanProperty::create("shrieking"));
pub static SIGNAL_FIRE: Lazy<BooleanProperty> = Lazy::new(|| BooleanProperty::create("signal_fire"));
pub static SNOWY: Lazy<BooleanProperty> = Lazy::new(|| BooleanProperty::create("snowy"));
pub static SOURCE: Lazy<BooleanProperty> = Lazy::new(|| BooleanProperty::create("source"));
pub static TIP: Lazy<BooleanProperty> = Lazy::new(|| BooleanProperty::create("tip"));
pub static TRIGGERED: Lazy<BooleanProperty> = Lazy::new(|| BooleanProperty::create("triggered"));
pub static UNSTABLE: Lazy<BooleanProperty> = Lazy::new(|| BooleanProperty::create("unstable"));
pub static WATERLOGGED: Lazy<BooleanProperty> = Lazy::new(|| BooleanProperty::create("waterlogged"));
pub static UP: Lazy<BooleanProperty> = Lazy::new(|| BooleanProperty::create("up"));
pub static DOWN: Lazy<BooleanProperty> = Lazy::new(|| BooleanProperty::create("down"));
pub static NORTH: Lazy<BooleanProperty> = Lazy::new(|| BooleanProperty::create("north"));
pub static EAST: Lazy<BooleanProperty> = Lazy::new(|| BooleanProperty::create("east"));
pub static SOUTH: Lazy<BooleanProperty> = Lazy::new(|| BooleanProperty::create("south"));
pub static WEST: Lazy<BooleanProperty> = Lazy::new(|| BooleanProperty::create("west"));
pub static SLOT_0_OCCUPIED: Lazy<BooleanProperty> = Lazy::new(|| BooleanProperty::create("slot_0_occupied"));
pub static SLOT_1_OCCUPIED: Lazy<BooleanProperty> = Lazy::new(|| BooleanProperty::create("slot_1_occupied"));
pub static SLOT_2_OCCUPIED: Lazy<BooleanProperty> = Lazy::new(|| BooleanProperty::create("slot_2_occupied"));
pub static SLOT_3_OCCUPIED: Lazy<BooleanProperty> = Lazy::new(|| BooleanProperty::create("slot_3_occupied"));
pub static SLOT_4_OCCUPIED: Lazy<BooleanProperty> = Lazy::new(|| BooleanProperty::create("slot_4_occupied"));
pub static SLOT_5_OCCUPIED: Lazy<BooleanProperty> = Lazy::new(|| BooleanProperty::create("slot_5_occupied"));
pub static CRACKED: Lazy<BooleanProperty> = Lazy::new(|| BooleanProperty::create("cracked"));
pub static CRAFTING: Lazy<BooleanProperty> = Lazy::new(|| BooleanProperty::create("crafting"));
pub static OMINOUS: Lazy<BooleanProperty> = Lazy::new(|| BooleanProperty::create("ominous"));
pub static MAP: Lazy<BooleanProperty> = Lazy::new(|| BooleanProperty::create("map"));

// Enum properties for Axis
pub static HORIZONTAL_AXIS: Lazy<EnumProperty<Axis>> = Lazy::new(|| {
    EnumProperty::create("axis", &[(Axis::X, "x"), (Axis::Z, "z")])
});
pub static AXIS: Lazy<EnumProperty<Axis>> = Lazy::new(|| {
    EnumProperty::create("axis", &[(Axis::X, "x"), (Axis::Y, "y"), (Axis::Z, "z")])
});

// Enum properties for Direction
pub static FACING: Lazy<EnumProperty<Direction>> = Lazy::new(|| {
    EnumProperty::create(
        "facing",
        &[
            (Direction::North, "north"),
            (Direction::East, "east"),
            (Direction::South, "south"),
            (Direction::West, "west"),
            (Direction::Up, "up"),
            (Direction::Down, "down"),
        ],
    )
});
pub static FACING_HOPPER: Lazy<EnumProperty<Direction>> = Lazy::new(|| {
    EnumProperty::create(
        "facing",
        &[
            (Direction::Down, "down"),
            (Direction::North, "north"),
            (Direction::South, "south"),
            (Direction::West, "west"),
            (Direction::East, "east"),
        ],
    )
});
pub static HORIZONTAL_FACING: Lazy<EnumProperty<Direction>> = Lazy::new(|| {
    EnumProperty::create(
        "facing",
        &[
            (Direction::North, "north"),
            (Direction::South, "south"),
            (Direction::West, "west"),
            (Direction::East, "east"),
        ],
    )
});
pub static VERTICAL_DIRECTION: Lazy<EnumProperty<Direction>> = Lazy::new(|| {
    EnumProperty::create("vertical_direction", &[(Direction::Up, "up"), (Direction::Down, "down")])
});

// Integer properties
pub static FLOWER_AMOUNT: Lazy<IntegerProperty> = Lazy::new(|| IntegerProperty::create("flower_amount", 1, 4));
pub static SEGMENT_AMOUNT: Lazy<IntegerProperty> = Lazy::new(|| IntegerProperty::create("segment_amount", 1, 4));

// Enum property for FrontAndTop
pub static ORIENTATION: Lazy<EnumProperty<FrontAndTop>> = Lazy::new(|| {
    EnumProperty::create(
        "orientation",
        &FrontAndTop::VALUES.iter().map(|v| (*v, v.as_str())).collect::<Vec<_>>(),
    )
});

// Enum property for ChestType  
pub static CHEST_TYPE: Lazy<EnumProperty<ChestType>> = Lazy::new(|| {
    EnumProperty::create(
        "type",
        &ChestType::VALUES.iter().map(|v| (*v, v.as_str())).collect::<Vec<_>>(),
    )
});

// Basic enum properties
pub static ATTACH_FACE: Lazy<BasicEnumProperty> = Lazy::new(|| BasicEnumProperty::create("face", &["floor", "wall", "ceiling"]));
pub static BELL_ATTACHMENT: Lazy<BasicEnumProperty> = Lazy::new(|| BasicEnumProperty::create("attachment", &["floor", "ceiling", "single_wall", "double_wall"]));
pub static EAST_WALL: Lazy<BasicEnumProperty> = Lazy::new(|| BasicEnumProperty::create("east", &["none", "low", "tall"]));
pub static NORTH_WALL: Lazy<BasicEnumProperty> = Lazy::new(|| BasicEnumProperty::create("north", &["none", "low", "tall"]));
pub static SOUTH_WALL: Lazy<BasicEnumProperty> = Lazy::new(|| BasicEnumProperty::create("south", &["none", "low", "tall"]));
pub static WEST_WALL: Lazy<BasicEnumProperty> = Lazy::new(|| BasicEnumProperty::create("west", &["none", "low", "tall"]));
pub static EAST_REDSTONE: Lazy<BasicEnumProperty> = Lazy::new(|| BasicEnumProperty::create("east", &["up", "side", "none"]));
pub static NORTH_REDSTONE: Lazy<BasicEnumProperty> = Lazy::new(|| BasicEnumProperty::create("north", &["up", "side", "none"]));
pub static SOUTH_REDSTONE: Lazy<BasicEnumProperty> = Lazy::new(|| BasicEnumProperty::create("south", &["up", "side", "none"]));
pub static WEST_REDSTONE: Lazy<BasicEnumProperty> = Lazy::new(|| BasicEnumProperty::create("west", &["up", "side", "none"]));
pub static DOUBLE_BLOCK_HALF: Lazy<BasicEnumProperty> = Lazy::new(|| BasicEnumProperty::create("half", &["upper", "lower"]));
pub static HALF: Lazy<BasicEnumProperty> = Lazy::new(|| BasicEnumProperty::create("half", &["top", "bottom"]));
pub static SIDE_CHAIN_PART: Lazy<BasicEnumProperty> = Lazy::new(|| BasicEnumProperty::create("side_chain", &["unconnected", "right", "center", "left"]));
pub static RAIL_SHAPE: Lazy<BasicEnumProperty> = Lazy::new(|| BasicEnumProperty::create("shape", &["north_south", "east_west", "ascending_east", "ascending_west", "ascending_north", "ascending_south", "south_east", "south_west", "north_west", "north_east"]));
pub static RAIL_SHAPE_STRAIGHT: Lazy<BasicEnumProperty> = Lazy::new(|| BasicEnumProperty::create("shape", &["north_south", "east_west", "ascending_east", "ascending_west", "ascending_north", "ascending_south"]));
pub static BED_PART: Lazy<BasicEnumProperty> = Lazy::new(|| BasicEnumProperty::create("part", &["head", "foot"]));
pub static MODE_COMPARATOR: Lazy<BasicEnumProperty> = Lazy::new(|| BasicEnumProperty::create("mode", &["compare", "subtract"]));
pub static DOOR_HINGE: Lazy<BasicEnumProperty> = Lazy::new(|| BasicEnumProperty::create("hinge", &["left", "right"]));
pub static NOTEBLOCK_INSTRUMENT: Lazy<BasicEnumProperty> = Lazy::new(|| BasicEnumProperty::create("instrument", &["harp", "basedrum", "snare", "hat", "bass", "flute", "bell", "guitar", "chime", "xylophone", "iron_xylophone", "cow_bell", "didgeridoo", "bit", "banjo", "pling", "trumpet", "trumpet_exposed", "trumpet_oxidized", "trumpet_weathered", "zombie", "skeleton", "creeper", "dragon", "wither_skeleton", "piglin", "custom_head"]));
pub static PISTON_TYPE: Lazy<BasicEnumProperty> = Lazy::new(|| BasicEnumProperty::create("type", &["normal", "sticky"]));
pub static SLAB_TYPE: Lazy<BasicEnumProperty> = Lazy::new(|| BasicEnumProperty::create("type", &["top", "bottom", "double"]));
pub static STAIRS_SHAPE: Lazy<BasicEnumProperty> = Lazy::new(|| BasicEnumProperty::create("shape", &["straight", "inner_left", "inner_right", "outer_left", "outer_right"]));
pub static STRUCTUREBLOCK_MODE: Lazy<BasicEnumProperty> = Lazy::new(|| BasicEnumProperty::create("mode", &["save", "load", "corner", "data"]));
pub static BAMBOO_LEAVES: Lazy<BasicEnumProperty> = Lazy::new(|| BasicEnumProperty::create("leaves", &["none", "small", "large"]));
pub static TILT: Lazy<BasicEnumProperty> = Lazy::new(|| BasicEnumProperty::create("tilt", &["none", "unstable", "partial", "full"]));
pub static SPELEOTHEM_THICKNESS: Lazy<BasicEnumProperty> = Lazy::new(|| BasicEnumProperty::create("thickness", &["tip_merge", "tip", "frustum", "middle", "base"]));
pub static SCULK_SENSOR_PHASE: Lazy<BasicEnumProperty> = Lazy::new(|| BasicEnumProperty::create("sculk_sensor_phase", &["inactive", "active", "cooldown"]));
pub static TRIAL_SPAWNER_STATE: Lazy<BasicEnumProperty> = Lazy::new(|| BasicEnumProperty::create("trial_spawner_state", &["inactive", "waiting_for_players", "active", "waiting_for_reward_ejection", "ejecting_reward", "cooldown"]));
pub static VAULT_STATE: Lazy<BasicEnumProperty> = Lazy::new(|| BasicEnumProperty::create("vault_state", &["inactive", "active", "unlocking", "ejecting"]));
pub static CREAKING_HEART_STATE: Lazy<BasicEnumProperty> = Lazy::new(|| BasicEnumProperty::create("creaking_heart_state", &["uprooted", "dormant", "awake"]));
pub static TEST_BLOCK_MODE: Lazy<BasicEnumProperty> = Lazy::new(|| BasicEnumProperty::create("mode", &["start", "log", "fail", "accept"]));
pub static POTENT_SULFUR_STATE: Lazy<BasicEnumProperty> = Lazy::new(|| BasicEnumProperty::create("potent_sulfur_state", &["dry", "wet", "dormant", "erupting", "continuous"]));
pub static COPPER_GOLEM_POSE: Lazy<BasicEnumProperty> = Lazy::new(|| BasicEnumProperty::create("copper_golem_pose", &["standing", "sitting", "running", "star"]));

// Integer properties for age, level, etc.
pub static AGE_1: Lazy<IntegerProperty> = Lazy::new(|| IntegerProperty::create("age", 0, 1));
pub static AGE_2: Lazy<IntegerProperty> = Lazy::new(|| IntegerProperty::create("age", 0, 2));
pub static AGE_3: Lazy<IntegerProperty> = Lazy::new(|| IntegerProperty::create("age", 0, 3));
pub static AGE_4: Lazy<IntegerProperty> = Lazy::new(|| IntegerProperty::create("age", 0, 4));
pub static AGE_5: Lazy<IntegerProperty> = Lazy::new(|| IntegerProperty::create("age", 0, 5));
pub static AGE_7: Lazy<IntegerProperty> = Lazy::new(|| IntegerProperty::create("age", 0, 7));
pub static AGE_15: Lazy<IntegerProperty> = Lazy::new(|| IntegerProperty::create("age", 0, 15));
pub static AGE_25: Lazy<IntegerProperty> = Lazy::new(|| IntegerProperty::create("age", 0, 25));
pub static BITES: Lazy<IntegerProperty> = Lazy::new(|| IntegerProperty::create("bites", 0, 6));
pub static CANDLES: Lazy<IntegerProperty> = Lazy::new(|| IntegerProperty::create("candles", 1, 4));
pub static DELAY: Lazy<IntegerProperty> = Lazy::new(|| IntegerProperty::create("delay", 1, 4));
pub static DISTANCE: Lazy<IntegerProperty> = Lazy::new(|| IntegerProperty::create("distance", 1, 7));
pub static EGGS: Lazy<IntegerProperty> = Lazy::new(|| IntegerProperty::create("eggs", 1, 4));
pub static HATCH: Lazy<IntegerProperty> = Lazy::new(|| IntegerProperty::create("hatch", 0, 2));
pub static LAYERS: Lazy<IntegerProperty> = Lazy::new(|| IntegerProperty::create("layers", 1, 8));
pub static LEVEL_CAULDRON: Lazy<IntegerProperty> = Lazy::new(|| IntegerProperty::create("level", 1, 3));
pub static LEVEL_COMPOSTER: Lazy<IntegerProperty> = Lazy::new(|| IntegerProperty::create("level", 0, 8));
pub static LEVEL_FLOWING: Lazy<IntegerProperty> = Lazy::new(|| IntegerProperty::create("level", 1, 8));
pub static LEVEL_HONEY: Lazy<IntegerProperty> = Lazy::new(|| IntegerProperty::create("honey_level", 0, 5));
pub static LEVEL: Lazy<IntegerProperty> = Lazy::new(|| IntegerProperty::create("level", 0, 15));
pub static MOISTURE: Lazy<IntegerProperty> = Lazy::new(|| IntegerProperty::create("moisture", 0, 7));
pub static NOTE: Lazy<IntegerProperty> = Lazy::new(|| IntegerProperty::create("note", 0, 24));
pub static PICKLES: Lazy<IntegerProperty> = Lazy::new(|| IntegerProperty::create("pickles", 1, 4));
pub static POWER: Lazy<IntegerProperty> = Lazy::new(|| IntegerProperty::create("power", 0, 15));
pub static STAGE: Lazy<IntegerProperty> = Lazy::new(|| IntegerProperty::create("stage", 0, 1));
pub static STABILITY_DISTANCE: Lazy<IntegerProperty> = Lazy::new(|| IntegerProperty::create("distance", 0, 7));
pub static RESPAWN_ANCHOR_CHARGES: Lazy<IntegerProperty> = Lazy::new(|| IntegerProperty::create("charges", 0, 4));
pub static DRIED_GHAST_HYDRATION_LEVELS: Lazy<IntegerProperty> = Lazy::new(|| IntegerProperty::create("hydration", 0, 3));
pub static ROTATION_16: Lazy<IntegerProperty> = Lazy::new(|| IntegerProperty::create("rotation", 0, 15));
pub static DUSTED: Lazy<IntegerProperty> = Lazy::new(|| IntegerProperty::create("dusted", 0, 3));

#[cfg(test)]
mod tests {
    use super::*;

    /// Ported from: `Properties.NOTEBLOCK_INSTRUMENT`'s diff between GeyserMC/Geyser@7ccf9d3a0
    /// and @ee8e3d5c0, which inserted `trumpet`/`trumpet_exposed`/`trumpet_oxidized`/
    /// `trumpet_weathered` between `pling` and `zombie`.
    #[test]
    fn test_noteblock_instrument_includes_trumpet_variants() {
        let values = NOTEBLOCK_INSTRUMENT.values();
        assert_eq!(values.len(), 27);

        let pling_index = values.iter().position(|v| v == "pling").unwrap();
        let zombie_index = values.iter().position(|v| v == "zombie").unwrap();
        assert_eq!(
            &values[pling_index + 1..zombie_index],
            &["trumpet", "trumpet_exposed", "trumpet_oxidized", "trumpet_weathered"]
        );
    }
}
