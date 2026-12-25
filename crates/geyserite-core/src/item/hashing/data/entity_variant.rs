//! The names of the entity variants that are no registries on Java, ordered by their Java ID
//!
//! Ported from: org/geysermc/geyser/item/hashing/data/entity/AxolotlVariant.java
//! Ported from: org/geysermc/geyser/item/hashing/data/entity/FoxVariant.java
//! Ported from: org/geysermc/geyser/item/hashing/data/entity/HorseVariant.java
//! Ported from: org/geysermc/geyser/item/hashing/data/entity/LlamaVariant.java
//! Ported from: org/geysermc/geyser/item/hashing/data/entity/MooshroomVariant.java
//! Ported from: org/geysermc/geyser/item/hashing/data/entity/ParrotVariant.java
//! Ported from: org/geysermc/geyser/item/hashing/data/entity/RabbitVariant.java
//! Ported from: org/geysermc/geyser/item/hashing/data/entity/SalmonVariant.java
//! Ported from: org/geysermc/geyser/item/hashing/data/entity/TropicalFishPattern.java
//! Ported from: org/geysermc/geyser/item/hashing/data/entity/VillagerVariant.java

pub const AXOLOTL: &[&str] = &["lucy", "wild", "gold", "cyan", "blue"];
pub const FOX: &[&str] = &["red", "snow"];
pub const HORSE: &[&str] =
    &["white", "creamy", "chestnut", "brown", "black", "gray", "dark_brown"];
pub const LLAMA: &[&str] = &["creamy", "white", "brown", "gray"];
pub const MOOSHROOM: &[&str] = &["red", "brown"];
pub const PARROT: &[&str] = &["red_blue", "blue", "green", "yellow_blue", "gray"];
pub const SALMON: &[&str] = &["small", "medium", "large"];
/// Unlike the others this one is a registry
pub const VILLAGER: &[&str] = &["desert", "jungle", "plains", "savanna", "snow", "swamp", "taiga"];

const RABBIT: &[&str] = &["brown", "white", "black", "white_splotched", "gold", "salt"];
const EVIL_RABBIT: i32 = 99;

const SMALL_FISH: &[&str] = &["kob", "sunstreak", "snooper", "dasher", "brinely", "spotty"];
const LARGE_FISH: &[&str] = &["flopper", "stripey", "glitter", "blockfish", "betty", "clayfish"];

pub fn rabbit(id: i32) -> Option<&'static str> {
    if id == EVIL_RABBIT {
        return Some("evil");
    }
    RABBIT.get(usize::try_from(id).ok()?).copied()
}

/// The size is in the lowest byte of the ID, the pattern above it
pub fn tropical_fish_pattern(id: i32) -> Option<&'static str> {
    let patterns = match id & 0xFF {
        0 => SMALL_FISH,
        1 => LARGE_FISH,
        _ => return None,
    };
    patterns.get(usize::try_from(id >> 8).ok()?).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variants_with_gaps_in_their_ids() {
        assert_eq!(rabbit(5), Some("salt"));
        assert_eq!(rabbit(99), Some("evil"));
        assert_eq!(rabbit(6), None);
        assert_eq!(tropical_fish_pattern(0x500), Some("spotty"));
        assert_eq!(tropical_fish_pattern(0x001), Some("flopper"));
        assert_eq!(tropical_fish_pattern(0x501), Some("clayfish"));
        assert_eq!(tropical_fish_pattern(0x002), None);
        assert_eq!(tropical_fish_pattern(0x601), None);
    }
}
