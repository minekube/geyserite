//! The keys of the Java registries that are used here
//!
//! Ported from: org/geysermc/geyser/session/cache/registry/JavaRegistries.java

macro_rules! java_registries {
    ($(#[$meta:meta])* $list:ident: $($name:ident = $key:literal,)*) => {
        impl JavaRegistries {
            $(pub const $name: &'static str = concat!("minecraft:", $key);)*

            $(#[$meta])*
            pub const $list: &'static [&'static str] = &[$(Self::$name),*];
        }
    };
}

pub struct JavaRegistries;

java_registries! {
    /// Registries that are the same on every server
    HARDCODED:
    BLOCK = "block",
    ITEM = "item",
    ENTITY_TYPE = "entity_type",
}

java_registries! {
    /// Registries that the server sends. Geyser ignores all others.
    DATA_DRIVEN:
    CHAT_TYPE = "chat_type",
    DIMENSION_TYPE = "dimension_type",
    BIOME = "worldgen/biome",
    ENCHANTMENT = "enchantment",
    BANNER_PATTERN = "banner_pattern",
    INSTRUMENT = "instrument",
    JUKEBOX_SONG = "jukebox_song",
    PAINTING_VARIANT = "painting_variant",
    TRIM_MATERIAL = "trim_material",
    TRIM_PATTERN = "trim_pattern",
    DAMAGE_TYPE = "damage_type",
    DIALOG = "dialog",
    WORLD_CLOCK = "world_clock",
    DECORATED_POT_PATTERN = "decorated_pot_pattern",
    BLOCK_TRANSFORMER = "block_transformer",
    CAT_VARIANT = "cat_variant",
    CAT_SOUND_VARIANT = "cat_sound_variant",
    FROG_VARIANT = "frog_variant",
    WOLF_VARIANT = "wolf_variant",
    WOLF_SOUND_VARIANT = "wolf_sound_variant",
    PIG_VARIANT = "pig_variant",
    PIG_SOUND_VARIANT = "pig_sound_variant",
    COW_VARIANT = "cow_variant",
    COW_SOUND_VARIANT = "cow_sound_variant",
    CHICKEN_VARIANT = "chicken_variant",
    CHICKEN_SOUND_VARIANT = "chicken_sound_variant",
    ZOMBIE_NAUTILUS_VARIANT = "zombie_nautilus_variant",
}
