//! Java registry keys
//!
//! Ported from: org/geysermc/geyser/session/cache/registry/JavaRegistries.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/registry/JavaRegistries.java

use super::{JavaRegistryKey, RegistryEntryData};
use once_cell::sync::Lazy;
use std::collections::HashMap;

/// Placeholder for various registry types
/// TODO: Replace with actual types when ported
pub type Block = String;
pub type Item = String;
pub type EntityType = String;
pub type ChatType = String;
pub type JavaDimension = String;
pub type Biome = i32;
pub type Enchantment = String;
pub type BannerPattern = String;
pub type GeyserInstrument = String;
pub type JukeboxSong = String;
pub type PaintingType = String;
pub type TrimMaterial = String;
pub type TrimPattern = String;
pub type RegistryUnit = ();
pub type Dialog = String;
pub type CatVariant = String;
pub type FrogVariant = String;
pub type WolfVariant = String;
pub type PigVariant = String;
pub type CowVariant = String;
pub type ChickenVariant = String;
pub type ZombieNautilusVariant = String;

/// Stores JavaRegistryKey constants for all Java registries
///
/// These registries are used for loading data-driven objects, tags, or both.
pub struct JavaRegistries;

// Static registry of all keys
static REGISTRY_KEYS: Lazy<HashMap<String, &'static str>> = Lazy::new(|| {
    let mut map = HashMap::new();
    map.insert("minecraft:block".to_string(), "block");
    map.insert("minecraft:item".to_string(), "item");
    map.insert("minecraft:entity_type".to_string(), "entity_type");
    map.insert("minecraft:chat_type".to_string(), "chat_type");
    map.insert("minecraft:dimension_type".to_string(), "dimension_type");
    map.insert("minecraft:worldgen/biome".to_string(), "worldgen/biome");
    map.insert("minecraft:enchantment".to_string(), "enchantment");
    map.insert("minecraft:banner_pattern".to_string(), "banner_pattern");
    map.insert("minecraft:instrument".to_string(), "instrument");
    map.insert("minecraft:jukebox_song".to_string(), "jukebox_song");
    map.insert("minecraft:painting_variant".to_string(), "painting_variant");
    map.insert("minecraft:trim_material".to_string(), "trim_material");
    map.insert("minecraft:trim_pattern".to_string(), "trim_pattern");
    map.insert("minecraft:damage_type".to_string(), "damage_type");
    map.insert("minecraft:dialog".to_string(), "dialog");
    map.insert("minecraft:cat_variant".to_string(), "cat_variant");
    map.insert("minecraft:frog_variant".to_string(), "frog_variant");
    map.insert("minecraft:wolf_variant".to_string(), "wolf_variant");
    map.insert("minecraft:wolf_sound_variant".to_string(), "wolf_sound_variant");
    map.insert("minecraft:pig_variant".to_string(), "pig_variant");
    map.insert("minecraft:cow_variant".to_string(), "cow_variant");
    map.insert("minecraft:chicken_variant".to_string(), "chicken_variant");
    map.insert("minecraft:zombie_nautilus_variant".to_string(), "zombie_nautilus_variant");
    map
});

impl JavaRegistries {
    /// Block registry key
    pub const BLOCK: &'static str = "minecraft:block";

    /// Item registry key
    pub const ITEM: &'static str = "minecraft:item";

    /// Entity type registry key
    pub const ENTITY_TYPE: &'static str = "minecraft:entity_type";

    /// Chat type registry key
    pub const CHAT_TYPE: &'static str = "minecraft:chat_type";

    /// Dimension type registry key
    pub const DIMENSION_TYPE: &'static str = "minecraft:dimension_type";

    /// Biome registry key
    pub const BIOME: &'static str = "minecraft:worldgen/biome";

    /// Enchantment registry key
    pub const ENCHANTMENT: &'static str = "minecraft:enchantment";

    /// Banner pattern registry key
    pub const BANNER_PATTERN: &'static str = "minecraft:banner_pattern";

    /// Instrument registry key
    pub const INSTRUMENT: &'static str = "minecraft:instrument";

    /// Jukebox song registry key
    pub const JUKEBOX_SONG: &'static str = "minecraft:jukebox_song";

    /// Painting variant registry key
    pub const PAINTING_VARIANT: &'static str = "minecraft:painting_variant";

    /// Trim material registry key
    pub const TRIM_MATERIAL: &'static str = "minecraft:trim_material";

    /// Trim pattern registry key
    pub const TRIM_PATTERN: &'static str = "minecraft:trim_pattern";

    /// Damage type registry key
    pub const DAMAGE_TYPE: &'static str = "minecraft:damage_type";

    /// Dialog registry key
    pub const DIALOG: &'static str = "minecraft:dialog";

    /// Cat variant registry key
    pub const CAT_VARIANT: &'static str = "minecraft:cat_variant";

    /// Frog variant registry key
    pub const FROG_VARIANT: &'static str = "minecraft:frog_variant";

    /// Wolf variant registry key
    pub const WOLF_VARIANT: &'static str = "minecraft:wolf_variant";

    /// Wolf sound variant registry key
    pub const WOLF_SOUND_VARIANT: &'static str = "minecraft:wolf_sound_variant";

    /// Pig variant registry key
    pub const PIG_VARIANT: &'static str = "minecraft:pig_variant";

    /// Cow variant registry key
    pub const COW_VARIANT: &'static str = "minecraft:cow_variant";

    /// Chicken variant registry key
    pub const CHICKEN_VARIANT: &'static str = "minecraft:chicken_variant";

    /// Zombie nautilus variant registry key
    pub const ZOMBIE_NAUTILUS_VARIANT: &'static str = "minecraft:zombie_nautilus_variant";

    /// Looks up a registry key by its identifier
    pub fn from_key(registry_key: &str) -> Option<&'static str> {
        REGISTRY_KEYS.get(registry_key).copied()
    }

    /// Gets all registry keys
    pub fn keys() -> Vec<&'static str> {
        REGISTRY_KEYS.values().copied().collect()
    }
}

/// Mapper function type for network IDs
pub type RegistryNetworkMapper<T> = fn(&T) -> i32;

/// Mapper function type for object to identifier
pub type RegistryObjectIdentifierMapper<T> = fn(&T) -> String;

/// Mapper function type for identifier to object
pub type RegistryIdentifierObjectMapper<T> = fn(&str) -> Option<T>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_registry_keys() {
        assert_eq!(JavaRegistries::BLOCK, "minecraft:block");
        assert_eq!(JavaRegistries::ITEM, "minecraft:item");
        assert_eq!(JavaRegistries::ENTITY_TYPE, "minecraft:entity_type");
    }

    #[test]
    fn test_from_key() {
        assert_eq!(
            JavaRegistries::from_key("minecraft:block"),
            Some("block")
        );
        assert_eq!(
            JavaRegistries::from_key("minecraft:item"),
            Some("item")
        );
        assert_eq!(JavaRegistries::from_key("nonexistent"), None);
    }

    #[test]
    fn test_keys() {
        let keys = JavaRegistries::keys();
        assert!(keys.len() > 20);
        assert!(keys.contains(&"block"));
        assert!(keys.contains(&"item"));
    }
}
