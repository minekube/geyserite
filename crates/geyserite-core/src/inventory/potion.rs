//! Potion types and mappings
//!
//! Ported from: org/geysermc/geyser/inventory/item/Potion.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/inventory/item/Potion.java
//!
//! Maps between Java potion identifiers, Bedrock potion IDs, and arrow particle colors.

use geyserite_protocol_java::data::PotionContents;

/// Potion types with their mappings
///
/// Each potion has:
/// - Java identifier (minecraft:water, minecraft:night_vision, etc.)
/// - Bedrock ID (used in potion items)
/// - Java particle color (RGB integer sent with tipped arrows)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Potion {
    Water = 0,
    Mundane = 1,
    Luck = 2,            // Does not exist in Bedrock
    Thick = 3,
    Awkward = 4,
    NightVision = 5,
    LongNightVision = 6,
    Invisibility = 7,
    LongInvisibility = 8,
    Leaping = 9,
    LongLeaping = 10,
    StrongLeaping = 11,
    FireResistance = 12,
    LongFireResistance = 13,
    Swiftness = 14,
    LongSwiftness = 15,
    StrongSwiftness = 16,
    Slowness = 17,
    LongSlowness = 18,
    WaterBreathing = 19,
    LongWaterBreathing = 20,
    Healing = 21,
    StrongHealing = 22,
    Harming = 23,
    StrongHarming = 24,
    Poison = 25,
    LongPoison = 26,
    StrongPoison = 27,
    Regeneration = 28,
    LongRegeneration = 29,
    StrongRegeneration = 30,
    Strength = 31,
    LongStrength = 32,
    StrongStrength = 33,
    Weakness = 34,
    LongWeakness = 35,
    TurtleMaster = 37,
    LongTurtleMaster = 38,
    StrongTurtleMaster = 39,
    SlowFalling = 40,
    LongSlowFalling = 41,
    StrongSlowness = 42,
    WindCharging = 43,
    Weaving = 44,
    Oozing = 45,
    Infestation = 46,
}

/// Arrow particle colors (Java RGB values)
///
/// These are the particle colors Java sends for tipped arrows.
/// Updated in upstream commit f0815a95a from https://minecraft.wiki/w/Effect_colors#Potion_colors
pub mod arrow_particle_colors {
    pub const NONE: i32 = 3694022;
    pub const NIGHT_VISION: i32 = 12779366;
    pub const INVISIBILITY: i32 = 16185078;
    pub const LEAPING: i32 = 16646020;
    pub const FIRE_RESISTANCE: i32 = 16750848;
    pub const SWIFTNESS: i32 = 3402751;
    pub const SLOWNESS: i32 = 9154528;
    pub const TURTLE_MASTER: i32 = 9274086;
    pub const TURTLE_MASTER_ENHANCED: i32 = 9274854;
    pub const WATER_BREATHING: i32 = 10017472;
    pub const HEALING: i32 = 16262179;
    pub const HARMING: i32 = 11101546;
    pub const POISON: i32 = 8889187;
    pub const REGENERATION: i32 = 13458603;
    pub const STRENGTH: i32 = 16762624;
    pub const WEAKNESS: i32 = 4738376;
    pub const LUCK: i32 = 5882118;
    pub const SLOW_FALLING: i32 = 15978425;
    pub const WIND_CHARGING: i32 = 12438015;
    pub const WEAVING: i32 = 7891290;
    pub const OOZING: i32 = 10092451;
    pub const INFESTATION: i32 = 9214860;
}

impl Potion {
    /// All potion variants, in the exact declaration order of upstream `Potion.java`.
    ///
    /// This order is load-bearing, not cosmetic: [`Potion::from_java_id`]/[`Potion::to_component`]
    /// index into (resp. search) this array by **Java enum ordinal** (`Potion.getByJavaId` does
    /// `VALUES[javaId]`, `Potion.toComponent` does `this.ordinal()`), and that ordinal is what
    /// `PotionContents.getPotionId()` carries on the wire. An earlier version of this array was
    /// ordered roughly by `bedrockId` instead (e.g. `Luck` placed third, right after `Mundane`,
    /// because `Luck`'s Bedrock id happens to be 2) and was missing `Oozing`/`Infestation`
    /// entirely - that made `from_java_id`/`to_component` resolve the wrong potion for every id
    /// from `Thick` (Java ordinal 2, was misread as `Luck`) onward. `bedrock_id()` itself was
    /// already correct (the enum discriminants below already match Java's `bedrockId` constructor
    /// argument) - only this array's *order* needed fixing to match Java's real ordinal
    /// declaration order:
    /// `WATER, MUNDANE, THICK, AWKWARD, NIGHT_VISION, LONG_NIGHT_VISION, INVISIBILITY,
    /// LONG_INVISIBILITY, LEAPING, LONG_LEAPING, STRONG_LEAPING, FIRE_RESISTANCE,
    /// LONG_FIRE_RESISTANCE, SWIFTNESS, LONG_SWIFTNESS, STRONG_SWIFTNESS, SLOWNESS, LONG_SLOWNESS,
    /// STRONG_SLOWNESS, TURTLE_MASTER, LONG_TURTLE_MASTER, STRONG_TURTLE_MASTER, WATER_BREATHING,
    /// LONG_WATER_BREATHING, HEALING, STRONG_HEALING, HARMING, STRONG_HARMING, POISON, LONG_POISON,
    /// STRONG_POISON, REGENERATION, LONG_REGENERATION, STRONG_REGENERATION, STRENGTH,
    /// LONG_STRENGTH, STRONG_STRENGTH, WEAKNESS, LONG_WEAKNESS, LUCK, SLOW_FALLING,
    /// LONG_SLOW_FALLING, WIND_CHARGING, WEAVING, OOZING, INFESTATION` (46 entries).
    pub const VALUES: [Potion; 46] = [
        Potion::Water,
        Potion::Mundane,
        Potion::Thick,
        Potion::Awkward,
        Potion::NightVision,
        Potion::LongNightVision,
        Potion::Invisibility,
        Potion::LongInvisibility,
        Potion::Leaping,
        Potion::LongLeaping,
        Potion::StrongLeaping,
        Potion::FireResistance,
        Potion::LongFireResistance,
        Potion::Swiftness,
        Potion::LongSwiftness,
        Potion::StrongSwiftness,
        Potion::Slowness,
        Potion::LongSlowness,
        Potion::StrongSlowness,
        Potion::TurtleMaster,
        Potion::LongTurtleMaster,
        Potion::StrongTurtleMaster,
        Potion::WaterBreathing,
        Potion::LongWaterBreathing,
        Potion::Healing,
        Potion::StrongHealing,
        Potion::Harming,
        Potion::StrongHarming,
        Potion::Poison,
        Potion::LongPoison,
        Potion::StrongPoison,
        Potion::Regeneration,
        Potion::LongRegeneration,
        Potion::StrongRegeneration,
        Potion::Strength,
        Potion::LongStrength,
        Potion::StrongStrength,
        Potion::Weakness,
        Potion::LongWeakness,
        Potion::Luck,
        Potion::SlowFalling,
        Potion::LongSlowFalling,
        Potion::WindCharging,
        Potion::Weaving,
        Potion::Oozing,
        Potion::Infestation,
    ];

    /// Get the Bedrock ID for this potion
    pub fn bedrock_id(self) -> i16 {
        self as i16
    }

    /// Get the tipped arrow ID for this potion
    ///
    /// The tipped arrow ID is the Bedrock potion ID + 1.
    pub fn tipped_arrow_id(self) -> i8 {
        (self.bedrock_id() + 1) as i8
    }

    /// Get the Java particle color for this potion
    pub fn java_color(self) -> i32 {
        use arrow_particle_colors::*;
        match self {
            Potion::Water | Potion::Mundane | Potion::Thick | Potion::Awkward => NONE,
            Potion::NightVision | Potion::LongNightVision => NIGHT_VISION,
            Potion::Invisibility | Potion::LongInvisibility => INVISIBILITY,
            Potion::Leaping | Potion::LongLeaping | Potion::StrongLeaping => LEAPING,
            Potion::FireResistance | Potion::LongFireResistance => FIRE_RESISTANCE,
            Potion::Swiftness | Potion::LongSwiftness | Potion::StrongSwiftness => SWIFTNESS,
            Potion::Slowness | Potion::LongSlowness | Potion::StrongSlowness => SLOWNESS,
            Potion::TurtleMaster | Potion::LongTurtleMaster => TURTLE_MASTER,
            Potion::StrongTurtleMaster => TURTLE_MASTER_ENHANCED,
            Potion::WaterBreathing | Potion::LongWaterBreathing => WATER_BREATHING,
            Potion::Healing | Potion::StrongHealing => HEALING,
            Potion::Harming | Potion::StrongHarming => HARMING,
            Potion::Poison | Potion::LongPoison | Potion::StrongPoison => POISON,
            Potion::Regeneration | Potion::LongRegeneration | Potion::StrongRegeneration => {
                REGENERATION
            }
            Potion::Strength | Potion::LongStrength | Potion::StrongStrength => STRENGTH,
            Potion::Weakness | Potion::LongWeakness => WEAKNESS,
            Potion::Luck => LUCK,
            Potion::SlowFalling | Potion::LongSlowFalling => SLOW_FALLING,
            Potion::WindCharging => WIND_CHARGING,
            Potion::Weaving => WEAVING,
            Potion::Oozing => OOZING,
            Potion::Infestation => INFESTATION,
        }
    }

    /// Get the Java identifier for this potion (e.g., "minecraft:night_vision")
    pub fn java_identifier(&self) -> &'static str {
        match self {
            Potion::Water => "minecraft:water",
            Potion::Mundane => "minecraft:mundane",
            Potion::Luck => "minecraft:luck",
            Potion::Thick => "minecraft:thick",
            Potion::Awkward => "minecraft:awkward",
            Potion::NightVision => "minecraft:night_vision",
            Potion::LongNightVision => "minecraft:long_night_vision",
            Potion::Invisibility => "minecraft:invisibility",
            Potion::LongInvisibility => "minecraft:long_invisibility",
            Potion::Leaping => "minecraft:leaping",
            Potion::LongLeaping => "minecraft:long_leaping",
            Potion::StrongLeaping => "minecraft:strong_leaping",
            Potion::FireResistance => "minecraft:fire_resistance",
            Potion::LongFireResistance => "minecraft:long_fire_resistance",
            Potion::Swiftness => "minecraft:swiftness",
            Potion::LongSwiftness => "minecraft:long_swiftness",
            Potion::StrongSwiftness => "minecraft:strong_swiftness",
            Potion::Slowness => "minecraft:slowness",
            Potion::LongSlowness => "minecraft:long_slowness",
            Potion::StrongSlowness => "minecraft:strong_slowness",
            Potion::TurtleMaster => "minecraft:turtle_master",
            Potion::LongTurtleMaster => "minecraft:long_turtle_master",
            Potion::StrongTurtleMaster => "minecraft:strong_turtle_master",
            Potion::WaterBreathing => "minecraft:water_breathing",
            Potion::LongWaterBreathing => "minecraft:long_water_breathing",
            Potion::Healing => "minecraft:healing",
            Potion::StrongHealing => "minecraft:strong_healing",
            Potion::Harming => "minecraft:harming",
            Potion::StrongHarming => "minecraft:strong_harming",
            Potion::Poison => "minecraft:poison",
            Potion::LongPoison => "minecraft:long_poison",
            Potion::StrongPoison => "minecraft:strong_poison",
            Potion::Regeneration => "minecraft:regeneration",
            Potion::LongRegeneration => "minecraft:long_regeneration",
            Potion::StrongRegeneration => "minecraft:strong_regeneration",
            Potion::Strength => "minecraft:strength",
            Potion::LongStrength => "minecraft:long_strength",
            Potion::StrongStrength => "minecraft:strong_strength",
            Potion::Weakness => "minecraft:weakness",
            Potion::LongWeakness => "minecraft:long_weakness",
            Potion::SlowFalling => "minecraft:slow_falling",
            Potion::LongSlowFalling => "minecraft:long_slow_falling",
            Potion::WindCharging => "minecraft:wind_charging",
            Potion::Weaving => "minecraft:weaving",
            Potion::Oozing => "minecraft:oozing",
            Potion::Infestation => "minecraft:infestation",
        }
    }

    /// Get a potion by Java identifier
    pub fn from_java_identifier(identifier: &str) -> Option<Potion> {
        for potion in Self::VALUES {
            if potion.java_identifier() == identifier {
                return Some(potion);
            }
        }
        None
    }

    /// Get a potion by Java ordinal (enum index)
    pub fn from_java_id(id: i32) -> Option<Potion> {
        if id >= 0 && (id as usize) < Self::VALUES.len() {
            Some(Self::VALUES[id as usize])
        } else {
            None
        }
    }

    /// Get a potion by Bedrock ID
    pub fn from_bedrock_id(id: i16) -> Option<Potion> {
        for potion in Self::VALUES {
            if potion.bedrock_id() == id {
                return Some(potion);
            }
        }
        None
    }

    /// Get a potion by tipped arrow damage value
    ///
    /// Tipped arrow damage = Bedrock ID + 1
    pub fn from_tipped_arrow_damage(damage: i16) -> Option<Potion> {
        Self::from_bedrock_id(damage - 1)
    }

    /// Convert a Java particle color to a Bedrock tipped arrow ID
    ///
    /// This is used when Java sends an arrow's potion effect color.
    /// We map it to Bedrock's tipped arrow ID for the CUSTOM_DISPLAY metadata.
    pub fn color_to_tipped_arrow_id(java_particle_color: i32) -> i8 {
        for potion in Self::VALUES {
            if potion.java_color() == java_particle_color {
                return potion.tipped_arrow_id();
            }
        }
        // No matching color - return 0 (no effect)
        0
    }

    /// Convert this potion to a PotionContents component
    ///
    /// The Java ordinal (enum index) is used as the potion ID.
    /// This matches the Java `Potion.toComponent()` method.
    pub fn to_component(self) -> PotionContents {
        // Find the ordinal (index) in VALUES array
        let ordinal = Self::VALUES
            .iter()
            .position(|&p| p == self)
            .unwrap_or(0) as i32;
        PotionContents::new(ordinal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tipped_arrow_id() {
        // Water is ID 0, so tipped arrow ID is 1
        assert_eq!(Potion::Water.tipped_arrow_id(), 1);

        // Night vision is ID 5, so tipped arrow ID is 6
        assert_eq!(Potion::NightVision.tipped_arrow_id(), 6);
    }

    #[test]
    fn test_color_to_tipped_arrow_id() {
        // Night vision color maps to night vision tipped arrow
        let id = Potion::color_to_tipped_arrow_id(arrow_particle_colors::NIGHT_VISION);
        assert_eq!(id, Potion::NightVision.tipped_arrow_id());

        // Unknown color returns 0
        let unknown = Potion::color_to_tipped_arrow_id(999999);
        assert_eq!(unknown, 0);
    }

    #[test]
    fn test_from_java_identifier() {
        let potion = Potion::from_java_identifier("minecraft:night_vision");
        assert_eq!(potion, Some(Potion::NightVision));

        let unknown = Potion::from_java_identifier("minecraft:unknown");
        assert!(unknown.is_none());
    }

    #[test]
    fn test_bedrock_ids() {
        // Verify some specific Bedrock IDs from Geyser
        assert_eq!(Potion::Water.bedrock_id(), 0);
        assert_eq!(Potion::NightVision.bedrock_id(), 5);
        assert_eq!(Potion::TurtleMaster.bedrock_id(), 37);
        assert_eq!(Potion::StrongSlowness.bedrock_id(), 42);
    }

    #[test]
    fn test_values_has_all_46_java_potions() {
        // Java's Potion enum declares exactly 46 constants.
        assert_eq!(Potion::VALUES.len(), 46);
    }

    #[test]
    fn test_from_java_id_matches_java_ordinal_declaration_order() {
        // These indices are the exact ordinal position of each constant in upstream
        // `Potion.java`'s declaration - NOT the bedrockId. THICK is ordinal 2 (declared third:
        // WATER, MUNDANE, THICK) even though its bedrockId is 3; LUCK is ordinal 39 (declared
        // second-to-last) even though its bedrockId is 2. A prior, buggy `VALUES` ordering
        // returned `Luck` for `from_java_id(2)` here - this test guards against that
        // regression.
        assert_eq!(Potion::from_java_id(0), Some(Potion::Water));
        assert_eq!(Potion::from_java_id(1), Some(Potion::Mundane));
        assert_eq!(Potion::from_java_id(2), Some(Potion::Thick));
        assert_eq!(Potion::from_java_id(3), Some(Potion::Awkward));
        assert_eq!(Potion::from_java_id(4), Some(Potion::NightVision));
        assert_eq!(Potion::from_java_id(19), Some(Potion::TurtleMaster));
        assert_eq!(Potion::from_java_id(39), Some(Potion::Luck));
        assert_eq!(Potion::from_java_id(44), Some(Potion::Oozing));
        assert_eq!(Potion::from_java_id(45), Some(Potion::Infestation));
        assert_eq!(Potion::from_java_id(46), None);
        assert_eq!(Potion::from_java_id(-1), None);
    }

    #[test]
    fn test_to_component_round_trips_through_from_java_id() {
        // `to_component().potion_id` must equal the Java ordinal `from_java_id` expects back -
        // this is exactly what `Potion::getByJavaId(potionContents.getPotionId())` /
        // `Potion.toComponent()` do in Java, so the two must be inverses of each other for
        // every variant.
        for potion in Potion::VALUES {
            let contents = potion.to_component();
            assert_eq!(Potion::from_java_id(contents.potion_id()), Some(potion));
        }
    }
}
