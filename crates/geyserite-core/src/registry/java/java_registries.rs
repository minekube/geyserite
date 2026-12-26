//! All registries of Java that are used here, and how to read those that the server sends
//!
//! Ported from: org/geysermc/geyser/registry/java/JavaRegistries.java
//! Ported from: org/geysermc/geyser/registry/java/reader/JavaRegistryReaders.java
//! Ported from: org/geysermc/geyser/registry/java/reader/KeyDependentJavaRegistryReader.java
//! Ported from: org/geysermc/geyser/entity/type/living/animal/VariantHolder.java (`reader`)

use std::sync::{Arc, LazyLock, OnceLock};

use bedrock_protocol_rs::types::EntityDamageCause;
use geyserite_protocol_java::data::component::{TrimMaterial, TrimPattern};
use geyserite_protocol_java::data::EntityType;
use geyserite_protocol_java::packets::clientbound::RegistryEntry;

use super::built_in_java_registries as built_in;
use super::reader::{Context, Reader};
use super::{JavaRegistry, JavaRegistryKey, JavaRegistryProvider, Keys, RegistryUnit};
use crate::entity::class::variants;
use crate::inventory::banner::BannerPattern;
use crate::inventory::instrument::GeyserInstrument;
use crate::inventory::trim_recipe::{read_trim_material, read_trim_pattern};
use crate::item::enchantment::Enchantment;
use crate::level::block::JavaBlock;
use crate::level::game_rule::GameRule;
use crate::level::jukebox_song::JukeboxSong;
use crate::level::{JavaBiome, JavaDimension, PaintingType};
use crate::session::cache::component_cache::ResolvedComponents;
use crate::session::cache::registry::RegistryDefaults;
use crate::session::dialog::Dialog;
use crate::text::chat_decoration::ChatDecoration;
use crate::translator::level::block::entity::read_decorated_pot_pattern;
use crate::translator::protocol::java::damage_event::read_damage_cause;

pub struct JavaRegistries;

/// The registries that are the same on every server
macro_rules! built_in_registries {
    ($($name:ident: $type:ty = $key:literal;)*) => {
        impl JavaRegistries {
            $(pub const $name: JavaRegistryKey<$type> =
                JavaRegistryKey { name: $key, registry: |_| &built_in::$name, inline_reader: None };)*

            pub const BUILT_IN: &'static [&'static str] = &[$($key),*];
        }
    };
}

built_in_registries! {
    BLOCK: &'static JavaBlock = "minecraft:block";
    // The class of an item isn't known here
    ITEM: RegistryUnit = "minecraft:item";
    ENTITY_TYPE: EntityType = "minecraft:entity_type";
    GAME_RULE: &'static GameRule = "minecraft:game_rule";
}

/// The registries that the server sends. The reader of a `keyed` one also gets the key of the
/// entry. Such a registry can't have entries that are written where they are used.
macro_rules! networked_registries {
    (@inline_reader inline $reader:expr) => { Some($reader) };
    (@inline_reader keyed $reader:expr) => { None };
    (@read inline $reader:expr, $key:expr, $context:expr) => { $reader($context) };
    (@read keyed $reader:expr, $key:expr, $context:expr) => { $reader($key, $context) };

    ($($name:ident $field:ident: $type:ty = $key:literal, $kind:ident $reader:expr;)*) => {
        impl JavaRegistries {
            $(pub const $name: JavaRegistryKey<$type> = JavaRegistryKey {
                name: $key,
                registry: |registries| &registries.networked.$field,
                inline_reader: networked_registries!(@inline_reader $kind $reader),
            };)*

            /// Geyser ignores all others that a server may send
            pub const NETWORKED: &'static [&'static str] = &[$($key),*];
        }

        #[derive(Debug, Default)]
        pub struct NetworkedRegistries {
            $($field: JavaRegistry<$type>,)*
            /// They only depend on the registries, so whoever has the same ones shares them
            pub(super) resolved_components: OnceLock<ResolvedComponents>,
        }

        impl NetworkedRegistries {
            pub fn keys(&self, registry: &str) -> Option<&Keys> {
                Some(match registry {
                    $($key => &self.$field,)*
                    _ => return None,
                })
            }

            /// Adds the keys of entries that are read later
            pub fn register(&mut self, registry: &str, entries: &[RegistryEntry]) {
                match registry {
                    $($key => {
                        entries.iter().for_each(|entry| self.$field.register(entry.id.clone()));
                        self.$field.shrink_to_fit();
                    })*
                    _ => {}
                }
            }

            /// Reads the entries of a registry. An entry that can't be read stays without a value.
            pub fn bind(
                registries: &JavaRegistryProvider,
                registry: &str,
                entries: &[RegistryEntry],
                defaults: &LazyLock<RegistryDefaults>,
            ) {
                match registry {
                    $($key => bind(registries, JavaRegistries::$name, entries, defaults, |key, context| {
                        // Not every reader needs all of them
                        let _ = (key, context);
                        networked_registries!(@read $kind $reader, key, context)
                    }),)*
                    _ => {}
                }
            }
        }
    };
}

const UNIT: Reader<RegistryUnit> = |_| Ok(RegistryUnit);

/// Bedrock doesn't know the variants that servers add, so these look like the usual one. The value
/// is the index of the variant in the names.
fn variant(key: &str, names: &[&str], usual: usize) -> Result<usize, String> {
    let name = key.strip_prefix("minecraft:");
    Ok(names.iter().position(|variant| Some(*variant) == name).unwrap_or(usual))
}

networked_registries! {
    CHAT_TYPE chat_type: Option<ChatDecoration> = "minecraft:chat_type", inline ChatDecoration::read_chat_type;
    DIMENSION_TYPE dimension_type: Arc<JavaDimension> = "minecraft:dimension_type",
        keyed |key, context| JavaDimension::read(key, context).map(Arc::new);
    BIOME biome: JavaBiome = "minecraft:worldgen/biome", keyed JavaBiome::read;
    ENCHANTMENT enchantment: Enchantment = "minecraft:enchantment", inline Enchantment::read;
    BANNER_PATTERN banner_pattern: BannerPattern = "minecraft:banner_pattern",
        keyed |key, _| Ok(BannerPattern::from_java_identifier(key).unwrap_or(BannerPattern::Base));
    INSTRUMENT instrument: GeyserInstrument = "minecraft:instrument", inline GeyserInstrument::read;
    JUKEBOX_SONG jukebox_song: JukeboxSong = "minecraft:jukebox_song", inline JukeboxSong::read;
    PAINTING_VARIANT painting_variant: PaintingType = "minecraft:painting_variant",
        keyed |key, _| Ok(PaintingType::by_key(key));
    TRIM_MATERIAL trim_material: TrimMaterial = "minecraft:trim_material", inline read_trim_material;
    TRIM_PATTERN trim_pattern: TrimPattern = "minecraft:trim_pattern", inline read_trim_pattern;
    DAMAGE_TYPE damage_type: EntityDamageCause = "minecraft:damage_type", inline read_damage_cause;
    DIALOG dialog: Arc<Dialog> = "minecraft:dialog", inline Dialog::read;
    WORLD_CLOCK world_clock: RegistryUnit = "minecraft:world_clock", inline UNIT;
    DECORATED_POT_PATTERN decorated_pot_pattern: &'static str = "minecraft:decorated_pot_pattern",
        inline read_decorated_pot_pattern;
    BLOCK_TRANSFORMER block_transformer: RegistryUnit = "minecraft:block_transformer", inline UNIT;

    CAT_VARIANT cat_variant: usize = "minecraft:cat_variant",
        keyed |key, _| variant(key, &variants::CAT, variants::BLACK_CAT);
    FROG_VARIANT frog_variant: usize = "minecraft:frog_variant", keyed |key, _| variant(key, &variants::FROG, 0);
    WOLF_VARIANT wolf_variant: usize = "minecraft:wolf_variant", keyed |key, _| variant(key, &variants::WOLF, 0);
    PIG_VARIANT pig_variant: usize = "minecraft:pig_variant", keyed |key, _| variant(key, &variants::TEMPERATURE, 0);
    COW_VARIANT cow_variant: usize = "minecraft:cow_variant", keyed |key, _| variant(key, &variants::TEMPERATURE, 0);
    CHICKEN_VARIANT chicken_variant: usize = "minecraft:chicken_variant",
        keyed |key, _| variant(key, &variants::TEMPERATURE, 0);
    ZOMBIE_NAUTILUS_VARIANT zombie_nautilus_variant: usize = "minecraft:zombie_nautilus_variant",
        keyed |key, _| variant(key, &variants::ZOMBIE_NAUTILUS, 0);

    CAT_SOUND_VARIANT cat_sound_variant: RegistryUnit = "minecraft:cat_sound_variant", inline UNIT;
    WOLF_SOUND_VARIANT wolf_sound_variant: RegistryUnit = "minecraft:wolf_sound_variant", inline UNIT;
    PIG_SOUND_VARIANT pig_sound_variant: RegistryUnit = "minecraft:pig_sound_variant", inline UNIT;
    COW_SOUND_VARIANT cow_sound_variant: RegistryUnit = "minecraft:cow_sound_variant", inline UNIT;
    CHICKEN_SOUND_VARIANT chicken_sound_variant: RegistryUnit = "minecraft:chicken_sound_variant", inline UNIT;
}

fn bind<T>(
    registries: &JavaRegistryProvider,
    registry: JavaRegistryKey<T>,
    entries: &[RegistryEntry],
    defaults: &LazyLock<RegistryDefaults>,
    read: impl Fn(&str, &Context) -> Result<T, String>,
) {
    let bound = registries.registry(registry);
    for ((id, key), entry) in bound.keys().enumerate().zip(entries) {
        // The server leaves out what Java has built in
        let data = entry.data.as_ref().or_else(|| defaults.get(registry.name, key));
        match read(key, &Context { registries, key: Some(key), data }) {
            Ok(value) => bound.bind(id, value),
            Err(error) => tracing::error!("Failed to read {key} of {}: {error}", registry.name),
        }
    }
}

impl JavaRegistries {
    /// Whether anything of a registry is used here
    pub fn is_known(registry: &str) -> bool {
        Self::BUILT_IN.contains(&registry) || Self::NETWORKED.contains(&registry)
    }
}
