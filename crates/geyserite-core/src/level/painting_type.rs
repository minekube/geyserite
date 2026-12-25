//! The paintings Bedrock has
//!
//! Ported from: org/geysermc/geyser/level/PaintingType.java

macro_rules! painting_types {
    ($($variant:ident = ($java:literal, $bedrock:literal, $width:literal, $height:literal),)*) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum PaintingType {
            $($variant,)*
        }

        impl PaintingType {
            /// The painting that Java calls like this. For all others it's the kebab.
            ///
            /// Ported from: `PaintingType.getByName`
            pub fn by_key(key: &str) -> Self {
                match key.strip_prefix("minecraft:") {
                    $(Some($java) => Self::$variant,)*
                    _ => Self::Kebab,
                }
            }

            pub fn bedrock_name(self) -> &'static str {
                match self {
                    $(Self::$variant => $bedrock,)*
                }
            }

            /// Width and height in blocks
            pub fn size(self) -> (i32, i32) {
                match self {
                    $(Self::$variant => ($width, $height),)*
                }
            }
        }
    };
}

// Java's name, Bedrock's name, width and height
painting_types! {
    Kebab = ("kebab", "Kebab", 1, 1),
    Aztec = ("aztec", "Aztec", 1, 1),
    Alban = ("alban", "Alban", 1, 1),
    Aztec2 = ("aztec2", "Aztec2", 1, 1),
    Bomb = ("bomb", "Bomb", 1, 1),
    Plant = ("plant", "Plant", 1, 1),
    Wasteland = ("wasteland", "Wasteland", 1, 1),
    Wanderer = ("wanderer", "Wanderer", 1, 2),
    Graham = ("graham", "Graham", 1, 2),
    Pool = ("pool", "Pool", 2, 1),
    Courbet = ("courbet", "Courbet", 2, 1),
    Sunset = ("sunset", "Sunset", 2, 1),
    Sea = ("sea", "Sea", 2, 1),
    Creebet = ("creebet", "Creebet", 2, 1),
    Match = ("match", "Match", 2, 2),
    Bust = ("bust", "Bust", 2, 2),
    Stage = ("stage", "Stage", 2, 2),
    Void = ("void", "Void", 2, 2),
    SkullAndRoses = ("skull_and_roses", "SkullAndRoses", 2, 2),
    Wither = ("wither", "Wither", 2, 2),
    Fighters = ("fighters", "Fighters", 4, 2),
    Skeleton = ("skeleton", "Skeleton", 4, 3),
    DonkeyKong = ("donkey_kong", "DonkeyKong", 4, 3),
    Pointer = ("pointer", "Pointer", 4, 4),
    Pigscene = ("pigscene", "Pigscene", 4, 4),
    BurningSkull = ("burning_skull", "BurningSkull", 4, 4),
    Earth = ("earth", "Earth", 2, 2),
    Wind = ("wind", "Wind", 2, 2),
    Water = ("water", "Water", 2, 2),
    Fire = ("fire", "Fire", 2, 2),
    Meditative = ("meditative", "meditative", 1, 1),
    PrairieRide = ("prairie_ride", "prairie_ride", 1, 2),
    Baroque = ("baroque", "baroque", 2, 2),
    Humble = ("humble", "humble", 2, 2),
    Unpacked = ("unpacked", "unpacked", 4, 4),
    Backyard = ("backyard", "backyard", 3, 4),
    Bouquet = ("bouquet", "bouquet", 3, 3),
    Cavebird = ("cavebird", "cavebird", 3, 3),
    Changing = ("changing", "changing", 4, 2),
    Cotan = ("cotan", "cotan", 3, 3),
    Endboss = ("endboss", "endboss", 3, 3),
    Fern = ("fern", "fern", 3, 3),
    Finding = ("finding", "finding", 4, 2),
    Lowmist = ("lowmist", "lowmist", 4, 2),
    Orb = ("orb", "orb", 4, 4),
    Owlemons = ("owlemons", "owlemons", 3, 3),
    Passage = ("passage", "passage", 4, 2),
    Pond = ("pond", "pond", 3, 4),
    Sunflowers = ("sunflowers", "sunflowers", 3, 3),
    Tides = ("tides", "tides", 3, 3),
    Dennis = ("dennis", "dennis", 3, 3),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paintings_are_found_by_their_key() {
        let skull = PaintingType::by_key("minecraft:skull_and_roses");
        assert_eq!((skull.bedrock_name(), skull.size()), ("SkullAndRoses", (2, 2)));
        assert_eq!(PaintingType::by_key("minecraft:prairie_ride").size(), (1, 2));
        assert_eq!(PaintingType::by_key("minecraft:pond").size(), (3, 4));
        assert_eq!(PaintingType::by_key("minecraft:unknown"), PaintingType::Kebab);
        assert_eq!(PaintingType::by_key("other:pond"), PaintingType::Kebab);
    }
}
