//! Painting type enumeration
//!
//! Ported from: org/geysermc/geyser/level/PaintingType.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/PaintingType.java
//!
//! Defines all painting variants with their Bedrock names and dimensions.

/// Painting types with their Bedrock names and dimensions
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PaintingType {
    Kebab,
    Aztec,
    Alban,
    Aztec2,
    Bomb,
    Plant,
    Wasteland,
    Wanderer,
    Graham,
    Pool,
    Courbet,
    Sunset,
    Sea,
    Creebet,
    Match,
    Bust,
    Stage,
    Void,
    SkullAndRoses,
    Wither,
    Fighters,
    Skeleton,
    DonkeyKong,
    Pointer,
    Pigscene,
    BurningSkull,
    Earth,
    Wind,
    Water,
    Fire,
    Meditative,
    PrairieRide,
    Baroque,
    Humble,
    Unpacked,
    Backyard,
    Bouquet,
    Cavebird,
    Changing,
    Cotan,
    Endboss,
    Fern,
    Finding,
    Lowmist,
    Orb,
    Owlemons,
    Passage,
    Pond,
    Sunflowers,
    Tides,
    Dennis,
}

impl PaintingType {
    /// Get the Bedrock name for this painting
    pub fn bedrock_name(&self) -> &'static str {
        match self {
            PaintingType::Kebab => "Kebab",
            PaintingType::Aztec => "Aztec",
            PaintingType::Alban => "Alban",
            PaintingType::Aztec2 => "Aztec2",
            PaintingType::Bomb => "Bomb",
            PaintingType::Plant => "Plant",
            PaintingType::Wasteland => "Wasteland",
            PaintingType::Wanderer => "Wanderer",
            PaintingType::Graham => "Graham",
            PaintingType::Pool => "Pool",
            PaintingType::Courbet => "Courbet",
            PaintingType::Sunset => "Sunset",
            PaintingType::Sea => "Sea",
            PaintingType::Creebet => "Creebet",
            PaintingType::Match => "Match",
            PaintingType::Bust => "Bust",
            PaintingType::Stage => "Stage",
            PaintingType::Void => "Void",
            PaintingType::SkullAndRoses => "SkullAndRoses",
            PaintingType::Wither => "Wither",
            PaintingType::Fighters => "Fighters",
            PaintingType::Skeleton => "Skeleton",
            PaintingType::DonkeyKong => "DonkeyKong",
            PaintingType::Pointer => "Pointer",
            PaintingType::Pigscene => "Pigscene",
            PaintingType::BurningSkull => "BurningSkull",
            PaintingType::Earth => "Earth",
            PaintingType::Wind => "Wind",
            PaintingType::Water => "Water",
            PaintingType::Fire => "Fire",
            PaintingType::Meditative => "meditative",
            PaintingType::PrairieRide => "prairie_ride",
            PaintingType::Baroque => "baroque",
            PaintingType::Humble => "humble",
            PaintingType::Unpacked => "unpacked",
            PaintingType::Backyard => "backyard",
            PaintingType::Bouquet => "bouquet",
            PaintingType::Cavebird => "cavebird",
            PaintingType::Changing => "changing",
            PaintingType::Cotan => "cotan",
            PaintingType::Endboss => "endboss",
            PaintingType::Fern => "fern",
            PaintingType::Finding => "finding",
            PaintingType::Lowmist => "lowmist",
            PaintingType::Orb => "orb",
            PaintingType::Owlemons => "owlemons",
            PaintingType::Passage => "passage",
            PaintingType::Pond => "pond",
            PaintingType::Sunflowers => "sunflowers",
            PaintingType::Tides => "tides",
            PaintingType::Dennis => "dennis",
        }
    }

    /// Get the width in blocks
    pub fn width(&self) -> u8 {
        match self {
            PaintingType::Kebab
            | PaintingType::Aztec
            | PaintingType::Alban
            | PaintingType::Aztec2
            | PaintingType::Bomb
            | PaintingType::Plant
            | PaintingType::Wasteland
            | PaintingType::Wanderer
            | PaintingType::Graham
            | PaintingType::Meditative => 1,

            PaintingType::Pool
            | PaintingType::Courbet
            | PaintingType::Sunset
            | PaintingType::Sea
            | PaintingType::Creebet
            | PaintingType::Match
            | PaintingType::Bust
            | PaintingType::Stage
            | PaintingType::Void
            | PaintingType::SkullAndRoses
            | PaintingType::Wither
            | PaintingType::Earth
            | PaintingType::Wind
            | PaintingType::Water
            | PaintingType::Fire
            | PaintingType::PrairieRide
            | PaintingType::Baroque
            | PaintingType::Humble => 2,

            PaintingType::Backyard
            | PaintingType::Bouquet
            | PaintingType::Cavebird
            | PaintingType::Cotan
            | PaintingType::Endboss
            | PaintingType::Fern
            | PaintingType::Owlemons
            | PaintingType::Pond
            | PaintingType::Sunflowers
            | PaintingType::Tides
            | PaintingType::Dennis => 3,

            PaintingType::Fighters
            | PaintingType::Skeleton
            | PaintingType::DonkeyKong
            | PaintingType::Pointer
            | PaintingType::Pigscene
            | PaintingType::BurningSkull
            | PaintingType::Unpacked
            | PaintingType::Changing
            | PaintingType::Finding
            | PaintingType::Lowmist
            | PaintingType::Orb
            | PaintingType::Passage => 4,
        }
    }

    /// Get the height in blocks
    pub fn height(&self) -> u8 {
        match self {
            PaintingType::Kebab
            | PaintingType::Aztec
            | PaintingType::Alban
            | PaintingType::Aztec2
            | PaintingType::Bomb
            | PaintingType::Plant
            | PaintingType::Wasteland
            | PaintingType::Pool
            | PaintingType::Courbet
            | PaintingType::Sunset
            | PaintingType::Sea
            | PaintingType::Creebet
            | PaintingType::Meditative => 1,

            PaintingType::Wanderer
            | PaintingType::Graham
            | PaintingType::Match
            | PaintingType::Bust
            | PaintingType::Stage
            | PaintingType::Void
            | PaintingType::SkullAndRoses
            | PaintingType::Wither
            | PaintingType::Fighters
            | PaintingType::Earth
            | PaintingType::Wind
            | PaintingType::Water
            | PaintingType::Fire
            | PaintingType::PrairieRide
            | PaintingType::Baroque
            | PaintingType::Humble
            | PaintingType::Changing
            | PaintingType::Finding
            | PaintingType::Lowmist
            | PaintingType::Passage => 2,

            PaintingType::Skeleton
            | PaintingType::DonkeyKong
            | PaintingType::Bouquet
            | PaintingType::Cavebird
            | PaintingType::Cotan
            | PaintingType::Endboss
            | PaintingType::Fern
            | PaintingType::Owlemons
            | PaintingType::Sunflowers
            | PaintingType::Tides
            | PaintingType::Dennis => 3,

            PaintingType::Pointer
            | PaintingType::Pigscene
            | PaintingType::BurningSkull
            | PaintingType::Unpacked
            | PaintingType::Backyard
            | PaintingType::Orb
            | PaintingType::Pond => 4,
        }
    }

    /// Get painting by Java identifier path (e.g., "kebab")
    pub fn by_name(name: &str) -> Self {
        match name.to_lowercase().as_str() {
            "kebab" => PaintingType::Kebab,
            "aztec" => PaintingType::Aztec,
            "alban" => PaintingType::Alban,
            "aztec2" => PaintingType::Aztec2,
            "bomb" => PaintingType::Bomb,
            "plant" => PaintingType::Plant,
            "wasteland" => PaintingType::Wasteland,
            "wanderer" => PaintingType::Wanderer,
            "graham" => PaintingType::Graham,
            "pool" => PaintingType::Pool,
            "courbet" => PaintingType::Courbet,
            "sunset" => PaintingType::Sunset,
            "sea" => PaintingType::Sea,
            "creebet" => PaintingType::Creebet,
            "match" => PaintingType::Match,
            "bust" => PaintingType::Bust,
            "stage" => PaintingType::Stage,
            "void" => PaintingType::Void,
            "skull_and_roses" => PaintingType::SkullAndRoses,
            "wither" => PaintingType::Wither,
            "fighters" => PaintingType::Fighters,
            "skeleton" => PaintingType::Skeleton,
            "donkey_kong" => PaintingType::DonkeyKong,
            "pointer" => PaintingType::Pointer,
            "pigscene" => PaintingType::Pigscene,
            "burning_skull" => PaintingType::BurningSkull,
            "earth" => PaintingType::Earth,
            "wind" => PaintingType::Wind,
            "water" => PaintingType::Water,
            "fire" => PaintingType::Fire,
            "meditative" => PaintingType::Meditative,
            "prairie_ride" => PaintingType::PrairieRide,
            "baroque" => PaintingType::Baroque,
            "humble" => PaintingType::Humble,
            "unpacked" => PaintingType::Unpacked,
            "backyard" => PaintingType::Backyard,
            "bouquet" => PaintingType::Bouquet,
            "cavebird" => PaintingType::Cavebird,
            "changing" => PaintingType::Changing,
            "cotan" => PaintingType::Cotan,
            "endboss" => PaintingType::Endboss,
            "fern" => PaintingType::Fern,
            "finding" => PaintingType::Finding,
            "lowmist" => PaintingType::Lowmist,
            "orb" => PaintingType::Orb,
            "owlemons" => PaintingType::Owlemons,
            "passage" => PaintingType::Passage,
            "pond" => PaintingType::Pond,
            "sunflowers" => PaintingType::Sunflowers,
            "tides" => PaintingType::Tides,
            "dennis" => PaintingType::Dennis,
            _ => PaintingType::Kebab, // Default fallback
        }
    }
}

impl Default for PaintingType {
    fn default() -> Self {
        PaintingType::Kebab
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dimensions() {
        assert_eq!(PaintingType::Kebab.width(), 1);
        assert_eq!(PaintingType::Kebab.height(), 1);
        assert_eq!(PaintingType::Fighters.width(), 4);
        assert_eq!(PaintingType::Fighters.height(), 2);
        assert_eq!(PaintingType::BurningSkull.width(), 4);
        assert_eq!(PaintingType::BurningSkull.height(), 4);
    }

    #[test]
    fn test_bedrock_name() {
        assert_eq!(PaintingType::SkullAndRoses.bedrock_name(), "SkullAndRoses");
        assert_eq!(PaintingType::DonkeyKong.bedrock_name(), "DonkeyKong");
    }

    #[test]
    fn test_by_name() {
        assert_eq!(PaintingType::by_name("kebab"), PaintingType::Kebab);
        assert_eq!(PaintingType::by_name("skull_and_roses"), PaintingType::SkullAndRoses);
        assert_eq!(PaintingType::by_name("unknown"), PaintingType::Kebab);
    }
}
