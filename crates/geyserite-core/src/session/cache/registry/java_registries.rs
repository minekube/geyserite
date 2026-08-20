//! Java registry keys
//!
//! Ported from: org/geysermc/geyser/session/cache/registry/JavaRegistries.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/registry/JavaRegistries.java

use once_cell::sync::Lazy;
use std::collections::HashMap;

/// Type aliases for Java registry entry types.
///
/// These represent the object types stored in each registry.
/// Uses simple types that will be replaced with proper types as registries are ported.
///
/// NOTE (traced while investigating `item/types.rs`'s `ArmorItem` trim TODO): these aliases,
/// and the `JavaRegistries` key constants below, are currently dead/unused scaffolding - nothing
/// in the codebase looks them up or populates a registry keyed by them (confirmed via a
/// workspace-wide grep for `TRIM_MATERIAL`/`TRIM_PATTERN` usage; the only hits are within this
/// file). The registries that actually carry data today are the concrete, independently-typed
/// caches in `session/cache/registry_cache.rs` (`RegistryCache::trim_materials()` /
/// `trim_patterns()`, `dimensions()`, `biomes()`, `enchantments()`, `jukebox_songs()`, etc.),
/// populated by `translator/protocol/java/registry_data.rs`. Don't assume a `TRIM_MATERIAL`/
/// `TRIM_PATTERN` alias here reflects what's actually stored anywhere - check
/// `registry_cache.rs` instead.
#[allow(dead_code)]
pub type Block = String;
#[allow(dead_code)]
pub type Item = String;
#[allow(dead_code)]
pub type EntityType = String;
#[allow(dead_code)]
pub type ChatType = String;
#[allow(dead_code)]
pub type JavaDimension = String;
#[allow(dead_code)]
pub type Biome = i32;
#[allow(dead_code)]
pub type Enchantment = String;
#[allow(dead_code)]
pub type BannerPattern = String;
#[allow(dead_code)]
pub type GeyserInstrument = String;
#[allow(dead_code)]
pub type JukeboxSong = String;
#[allow(dead_code)]
pub type PaintingType = String;
#[allow(dead_code)]
pub type TrimMaterial = String;
#[allow(dead_code)]
pub type TrimPattern = String;
#[allow(dead_code)]
pub type RegistryUnit = ();
#[allow(dead_code)]
pub type Dialog = String;
#[allow(dead_code)]
pub type CatVariant = String;
#[allow(dead_code)]
pub type FrogVariant = String;
#[allow(dead_code)]
pub type WolfVariant = String;
#[allow(dead_code)]
pub type PigVariant = String;
#[allow(dead_code)]
pub type CowVariant = String;
#[allow(dead_code)]
pub type ChickenVariant = String;
#[allow(dead_code)]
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

// Mapper function types for registry operations.
// These are used for converting between registry entries and network IDs.
#[allow(dead_code)]
pub type RegistryNetworkMapper<T> = fn(&T) -> i32;
#[allow(dead_code)]
pub type RegistryObjectIdentifierMapper<T> = fn(&T) -> String;
#[allow(dead_code)]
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
