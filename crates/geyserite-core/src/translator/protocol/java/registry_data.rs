//! Java registry data translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaRegistryDataTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaRegistryDataTranslator.java
//!
//! Handles registry data sent during configuration phase.
//! Loads biomes, dimensions, damage types, and other registry data.

use nbtx::Value as NbtValue;
use std::collections::HashMap;
use std::sync::Arc;

use geyserite_api::util::Identifier;

use crate::inventory::instrument::GeyserInstrument;
use crate::item::enchantment::Enchantment;
use crate::item::Item;
use crate::session::cache::registry::{
    JavaRegistries, JavaRegistryKey, RegistryCacheLookup, RegistryEntryContext,
};
use crate::session::cache::{
    chat_style, BiomeData, ChatDecoration, ChatDecorationParameter, ChatType, DamageType, DimensionType,
    JukeboxSong, TrimMaterial, TrimPattern,
};
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

// Re-export from protocol crate for use in handler
pub use geyserite_protocol_java::packets::clientbound::RegistryEntry;

/// Java registry data packet
#[derive(Debug, Clone)]
pub struct ClientboundRegistryDataPacket {
    /// Registry identifier (e.g., "minecraft:worldgen/biome")
    pub registry_id: String,
    /// Registry entries
    pub entries: Vec<RegistryEntry>,
}

/// Translator for Java registry data packets
pub struct JavaRegistryDataTranslator;

impl PacketTranslator<ClientboundRegistryDataPacket> for JavaRegistryDataTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundRegistryDataPacket) {
        tracing::debug!(
            "Received registry data for '{}' with {} entries",
            packet.registry_id,
            packet.entries.len()
        );

        // Process registry data based on registry type
        // Different registries require different handling:
        match packet.registry_id.as_str() {
            "minecraft:dimension_type" => {
                let dimensions: Vec<_> = packet
                    .entries
                    .iter()
                    .enumerate()
                    .map(|(idx, entry)| {
                        let dim = parse_dimension_type(&entry.data);
                        (entry.id.clone(), idx as i32, dim)
                    })
                    .collect();

                let mut cache = session.registry_cache().write();
                cache.load_dimensions(dimensions);
            }
            "minecraft:worldgen/biome" => {
                let biomes: Vec<_> = packet
                    .entries
                    .iter()
                    .enumerate()
                    .map(|(idx, entry)| {
                        let biome = parse_biome_data(&entry.data);
                        (entry.id.clone(), idx as i32, biome)
                    })
                    .collect();

                let mut cache = session.registry_cache().write();
                cache.load_biomes(biomes);
            }
            "minecraft:damage_type" => {
                let damages: Vec<_> = packet
                    .entries
                    .iter()
                    .enumerate()
                    .map(|(idx, entry)| {
                        let damage = parse_damage_type(&entry.data);
                        (entry.id.clone(), idx as i32, damage)
                    })
                    .collect();

                let mut cache = session.registry_cache().write();
                cache.load_damage_types(damages);
            }
            "minecraft:chat_type" => {
                let chats: Vec<_> = packet
                    .entries
                    .iter()
                    .enumerate()
                    .map(|(idx, entry)| {
                        let chat = parse_chat_type(&entry.data);
                        (entry.id.clone(), idx as i32, chat)
                    })
                    .collect();

                let mut cache = session.registry_cache().write();
                cache.load_chat_types(chats);
            }
            "minecraft:trim_pattern" => {
                // Read through `crate::inventory::trim_recipe::read_trim_pattern` - the same
                // `RegistryEntryContext`-based reader Java registers for this registry
                // (`RegistryCache.register(JavaRegistries.TRIM_PATTERN, TrimRecipe::readTrimPattern)`),
                // same precedent as `minecraft:enchantment`/`minecraft:instrument` above. See
                // `read_trim_pattern_registry` below.
                let patterns = read_trim_pattern_registry(&packet.entries, Some(session));
                let mut cache = session.registry_cache().write();
                cache.load_trim_patterns(patterns);
            }
            "minecraft:trim_material" => {
                // Read through `crate::inventory::trim_recipe::read_trim_material` - same
                // precedent as `minecraft:trim_pattern` above. See `read_trim_material_registry`
                // below.
                let materials = read_trim_material_registry(&packet.entries, Some(session));
                let mut cache = session.registry_cache().write();
                cache.load_trim_materials(materials);
            }
            "minecraft:enchantment" => {
                // Unlike the other registries in this match, enchantments are read through
                // `Enchantment::read` - the same `RegistryEntryContext`-based reader Java
                // registers for this registry (`RegistryCache.register(JavaRegistries.ENCHANTMENT,
                // Enchantment::read)`), rather than a hand-rolled per-field parser. See
                // `read_enchantment_registry` below.
                let enchants = read_enchantment_registry(&packet.entries, Some(session));
                let mut cache = session.registry_cache().write();
                cache.load_enchantments(enchants);
            }
            "minecraft:instrument" => {
                // Read through `GeyserInstrument::read` - the same `RegistryEntryContext`-based
                // reader Java registers for this registry
                // (`RegistryCache.register(JavaRegistries.INSTRUMENT, GeyserInstrument::read)`),
                // same precedent as `minecraft:enchantment` above. See
                // `read_instrument_registry` below.
                let instruments = read_instrument_registry(&packet.entries, Some(session));
                let mut cache = session.registry_cache().write();
                cache.load_instruments(instruments);
            }
            "minecraft:jukebox_song" => {
                let songs: Vec<_> = packet
                    .entries
                    .iter()
                    .enumerate()
                    .map(|(idx, entry)| {
                        let song = parse_jukebox_song(&entry.data);
                        (entry.id.clone(), idx as i32, song)
                    })
                    .collect();

                let mut cache = session.registry_cache().write();
                cache.load_jukebox_songs(songs);
            }
            "minecraft:world_clock" => {
                // Registered in Java as `register(JavaRegistries.WORLD_CLOCK,
                // RegistryReader.UNIT)` - a "unit" registry (see `RegistryUnit`): only the
                // network ID <-> resource key mapping is needed, no per-entry data. Stored via
                // the same id<->identifier map used for the variant-holder registries below
                // (this isn't a "variant" registry, but the storage shape is identical).
                // `JavaSetTimeTranslator` looks entries up by key via
                // `RegistryCache::variant_registry_id` to resolve a dimension's `default_clock`
                // to the clock ID keying `ClientboundSetTimePacket.clock_updates`.
                let entries: Vec<_> = packet
                    .entries
                    .iter()
                    .enumerate()
                    .map(|(idx, entry)| (entry.id.clone(), idx as i32))
                    .collect();

                let mut cache = session.registry_cache().write();
                cache.load_variant_registry(&packet.registry_id, entries);
            }
            "minecraft:cat_variant"
            | "minecraft:frog_variant"
            | "minecraft:pig_variant"
            | "minecraft:cow_variant"
            | "minecraft:chicken_variant"
            | "minecraft:zombie_nautilus_variant"
            | "minecraft:banner_pattern" => {
                // These are "data-driven variant" registries (see
                // org/geysermc/geyser/entity/type/living/animal/VariantHolder.java). Java
                // resolves them into a typed `BuiltInVariant` via a `RegistryReader`
                // immediately; we just remember each entry's identifier by its network ID
                // (its position in this packet's entry list) and resolve on demand in
                // `crate::entity::variant::resolve_variant_ordinal`, since Cat/Frog/Pig/
                // Cow/Chicken/ZombieNautilus variants are handled by free functions rather
                // than per-species objects that could each own a resolved registry.
                let entries: Vec<_> = packet
                    .entries
                    .iter()
                    .enumerate()
                    .map(|(idx, entry)| (entry.id.clone(), idx as i32))
                    .collect();

                let mut cache = session.registry_cache().write();
                cache.load_variant_registry(&packet.registry_id, entries);
            }
            "minecraft:wolf_sound_variant"
            | "minecraft:cat_sound_variant"
            | "minecraft:pig_sound_variant"
            | "minecraft:cow_sound_variant"
            | "minecraft:chicken_sound_variant" => {
                // Registered in Java as `register(JavaRegistries.<X>_SOUND_VARIANT,
                // RegistryReader.UNIT)` - "unit" registries (id<->key only, no data), same
                // shape as `minecraft:world_clock` above. `wolf_sound_variant` predates this
                // diamond-merge (`7ccf9d3a0..ee8e3d5c0`); `cat`/`pig`/`cow`/`chicken_sound_variant`
                // were added by it (see `EntityDefinitions.java`'s new `.addTranslator(null) //
                // Sound variant` entries for Chicken/Cow/Pig/Cat). Nothing in Java itself
                // actually consumes this registry's contents yet (the corresponding entity
                // metadata field is also a `null` skip-translator on the Java side), so storing
                // it via the same id<->identifier map as the variant-holder registries below is
                // sufficient to match Java's currently-inert behavior - no consumer to wire up.
                let entries: Vec<_> = packet
                    .entries
                    .iter()
                    .enumerate()
                    .map(|(idx, entry)| (entry.id.clone(), idx as i32))
                    .collect();

                let mut cache = session.registry_cache().write();
                cache.load_variant_registry(&packet.registry_id, entries);
            }
            "minecraft:wolf_variant" | "minecraft:painting_variant" => {
                // These registries are logged but not yet stored
                // Full implementation would add specific caches for each
                for entry in &packet.entries {
                    tracing::trace!("{} entry: {}", packet.registry_id, entry.id);
                }
            }
            _ => {
                // Unknown or new registry type
                tracing::debug!(
                    "Unknown registry type '{}' with {} entries",
                    packet.registry_id,
                    packet.entries.len()
                );
            }
        }
    }
}

/// Helper to get a string from NBT data
fn get_string(data: &Option<NbtValue>, key: &str) -> String {
    data.as_ref()
        .and_then(|v| v.as_compound())
        .and_then(|c| c.get(key))
        .and_then(|v| v.as_string())
        .cloned()
        .unwrap_or_default()
}

/// Helper to get an int from NBT data
fn get_int(data: &Option<NbtValue>, key: &str) -> i32 {
    data.as_ref()
        .and_then(|v| v.as_compound())
        .and_then(|c| c.get(key))
        .and_then(|v| match v {
            NbtValue::Int(i) => Some(*i),
            NbtValue::Byte(b) => Some(*b as i32),
            NbtValue::Short(s) => Some(*s as i32),
            NbtValue::Long(l) => Some(*l as i32),
            _ => None,
        })
        .unwrap_or(0)
}

/// Helper to get an int from NBT data with default
fn get_int_or(data: &Option<NbtValue>, key: &str, default: i32) -> i32 {
    data.as_ref()
        .and_then(|v| v.as_compound())
        .and_then(|c| c.get(key))
        .and_then(|v| match v {
            NbtValue::Int(i) => Some(*i),
            NbtValue::Byte(b) => Some(*b as i32),
            NbtValue::Short(s) => Some(*s as i32),
            NbtValue::Long(l) => Some(*l as i32),
            _ => None,
        })
        .unwrap_or(default)
}

/// Helper to get a float from NBT data
fn get_float(data: &Option<NbtValue>, key: &str) -> f32 {
    data.as_ref()
        .and_then(|v| v.as_compound())
        .and_then(|c| c.get(key))
        .and_then(|v| match v {
            NbtValue::Float(f) => Some(*f),
            NbtValue::Double(d) => Some(*d as f32),
            _ => None,
        })
        .unwrap_or(0.0)
}

/// Helper to get a float from NBT data with default
fn get_float_or(data: &Option<NbtValue>, key: &str, default: f32) -> f32 {
    data.as_ref()
        .and_then(|v| v.as_compound())
        .and_then(|c| c.get(key))
        .and_then(|v| match v {
            NbtValue::Float(f) => Some(*f),
            NbtValue::Double(d) => Some(*d as f32),
            _ => None,
        })
        .unwrap_or(default)
}

/// Helper to get a double from NBT data
fn get_double(data: &Option<NbtValue>, key: &str) -> f64 {
    data.as_ref()
        .and_then(|v| v.as_compound())
        .and_then(|c| c.get(key))
        .and_then(|v| match v {
            NbtValue::Double(d) => Some(*d),
            NbtValue::Float(f) => Some(*f as f64),
            _ => None,
        })
        .unwrap_or(0.0)
}

/// Helper to get a bool from NBT data
fn get_bool(data: &Option<NbtValue>, key: &str) -> bool {
    data.as_ref()
        .and_then(|v| v.as_compound())
        .and_then(|c| c.get(key))
        .and_then(|v| match v {
            NbtValue::Byte(b) => Some(*b != 0),
            NbtValue::Int(i) => Some(*i != 0),
            _ => None,
        })
        .unwrap_or(false)
}

/// Helper to get an optional string from NBT data (`None` when the key is absent or not a
/// string, matching Java's `NbtMap.getString(key, null)` for the fields that use it - e.g.
/// `JavaDimension`'s `default_clock`).
fn get_string_opt(data: &Option<NbtValue>, key: &str) -> Option<String> {
    data.as_ref()
        .and_then(|v| v.as_compound())
        .and_then(|c| c.get(key))
        .and_then(|v| v.as_string())
        .filter(|s| !s.is_empty())
        .cloned()
}

/// Helper to get a long from NBT data
fn get_long(data: &Option<NbtValue>, key: &str) -> Option<i64> {
    data.as_ref()
        .and_then(|v| v.as_compound())
        .and_then(|c| c.get(key))
        .and_then(|v| match v {
            NbtValue::Long(l) => Some(*l),
            NbtValue::Int(i) => Some(*i as i64),
            _ => None,
        })
}

/// Helper to get a compound (nested map) from NBT data
fn get_compound<'a>(data: &'a Option<NbtValue>, key: &str) -> Option<&'a NbtValue> {
    data.as_ref()
        .and_then(|v| v.as_compound())
        .and_then(|c| c.get(key))
}

/// Helper to get a list from NBT data
#[allow(dead_code)]
fn get_list<'a>(data: &'a Option<NbtValue>, key: &str) -> Option<&'a Vec<NbtValue>> {
    data.as_ref()
        .and_then(|v| v.as_compound())
        .and_then(|c| c.get(key))
        .and_then(|v| v.as_list())
}

/// Parse dimension type from registry data
fn parse_dimension_type(data: &Option<NbtValue>) -> DimensionType {
    DimensionType {
        id: String::new(), // Set by caller
        registry_id: 0,    // Set by caller
        piglin_safe: get_bool(data, "piglin_safe"),
        natural: get_bool(data, "natural"),
        ambient_light: get_float_or(data, "ambient_light", 0.0),
        fixed_time: get_long(data, "fixed_time"),
        infiniburn: get_string(data, "infiniburn"),
        ultrawarm: get_bool(data, "ultrawarm"),
        has_ceiling: get_bool(data, "has_ceiling"),
        has_skylight: get_bool(data, "has_skylight"),
        min_y: get_int_or(data, "min_y", -64),
        height: get_int_or(data, "height", 384),
        logical_height: get_int_or(data, "logical_height", 384),
        coordinate_scale: get_double(data, "coordinate_scale"),
        bed_works: get_bool(data, "bed_works"),
        respawn_anchor_works: get_bool(data, "respawn_anchor_works"),
        monster_spawn_light_level: get_int(data, "monster_spawn_light_level"),
        monster_spawn_block_light_limit: get_int(data, "monster_spawn_block_light_limit"),
        default_clock: get_string_opt(data, "default_clock"),
    }
}

/// Parse biome data from registry data
fn parse_biome_data(data: &Option<NbtValue>) -> BiomeData {
    // Biome effects are nested in "effects" compound
    let effects = get_compound(data, "effects").cloned();

    BiomeData {
        id: String::new(),
        registry_id: 0,
        bedrock_id: 1, // Will be set when biome is registered
        temperature: get_float_or(data, "temperature", 0.8),
        downfall: get_float_or(data, "downfall", 0.4),
        has_precipitation: get_bool(data, "has_precipitation"),
        fog_color: get_int_or(&effects, "fog_color", 12638463),
        water_color: get_int_or(&effects, "water_color", 4159204),
        water_fog_color: get_int_or(&effects, "water_fog_color", 329011),
        sky_color: get_int_or(&effects, "sky_color", 7907327),
        grass_color_modifier: effects
            .as_ref()
            .and_then(|e| e.as_compound())
            .and_then(|c| c.get("grass_color_modifier"))
            .and_then(|v| v.as_string())
            .cloned(),
        foliage_color: effects
            .as_ref()
            .and_then(|e| e.as_compound())
            .and_then(|c| c.get("foliage_color"))
            .and_then(|v| match v {
                NbtValue::Int(i) => Some(*i),
                _ => None,
            }),
        grass_color: effects
            .as_ref()
            .and_then(|e| e.as_compound())
            .and_then(|c| c.get("grass_color"))
            .and_then(|v| match v {
                NbtValue::Int(i) => Some(*i),
                _ => None,
            }),
    }
}

/// Parse damage type from registry data
fn parse_damage_type(data: &Option<NbtValue>) -> DamageType {
    DamageType {
        id: String::new(),
        registry_id: 0,
        scaling: get_string(data, "scaling"),
        exhaustion: get_float(data, "exhaustion"),
        message_id: get_string(data, "message_id"),
        effects: get_string(data, "effects"),
    }
}

/// Parse a decoration from a compound NBT value
fn parse_decoration(compound: &NbtValue) -> ChatDecoration {
    let translation_key = compound
        .as_compound()
        .and_then(|c| c.get("translation_key"))
        .and_then(|v| v.as_string())
        .cloned()
        .unwrap_or_default();

    // Parameters is a list of strings like ["sender", "content"]
    let parameters = compound
        .as_compound()
        .and_then(|c| c.get("parameters"))
        .and_then(|v| v.as_list())
        .map(|list| {
            list.iter()
                .filter_map(|item| {
                    item.as_string()
                        .and_then(|s| ChatDecorationParameter::from_str(s))
                })
                .collect()
        })
        .unwrap_or_default();

    let style = compound
        .as_compound()
        .and_then(|c| c.get("style"))
        .map(chat_style)
        .unwrap_or_default();

    ChatDecoration {
        translation_key,
        parameters,
        style,
    }
}

/// Parse chat type from registry data
fn parse_chat_type(data: &Option<NbtValue>) -> ChatType {
    // Chat and narration decorations are nested compounds
    let chat = get_compound(data, "chat")
        .map(parse_decoration)
        .unwrap_or_default();

    let narration = get_compound(data, "narration")
        .map(parse_decoration)
        .unwrap_or_default();

    ChatType {
        id: String::new(),
        registry_id: 0,
        chat,
        narration,
    }
}

/// Reads `minecraft:trim_pattern` registry entries via
/// `crate::inventory::trim_recipe::read_trim_pattern`.
///
/// Ported from: `RegistryCache.readRegistry` as instantiated for `JavaRegistries.TRIM_PATTERN`
/// (`RegistryCache.register(JavaRegistries.TRIM_PATTERN, TrimRecipe::readTrimPattern)`), same
/// precedent as [`read_enchantment_registry`]/[`read_instrument_registry`] above - replaces the
/// former `parse_trim_pattern` hand-rolled parser, which read `asset_id`/`template_item`/`decal`
/// NBT fields the current pinned `upstream/GeyserMC/MCProtocolLib` wire format no longer sends
/// (see `crate::session::cache::TrimPattern`'s doc comment).
fn read_trim_pattern_registry(
    entries: &[RegistryEntry],
    session: Option<&GeyserSession>,
) -> Vec<(String, i32, TrimPattern)> {
    let key_id_map: HashMap<Identifier, i32> = HashMap::new();
    entries
        .iter()
        .enumerate()
        .map(|(idx, entry)| {
            let context = RegistryEntryContext::new(entry, &key_id_map, session);
            let resolved = crate::inventory::trim_recipe::read_trim_pattern(&context);
            let pattern = TrimPattern {
                id: String::new(),
                registry_id: 0,
                template_item: resolved.item_name,
            };
            (entry.id.clone(), idx as i32, pattern)
        })
        .collect()
}

/// Reads `minecraft:trim_material` registry entries via
/// `crate::inventory::trim_recipe::read_trim_material` - same precedent as
/// [`read_trim_pattern_registry`] above (replaces the former `parse_trim_material` hand-rolled
/// parser, which read `asset_name`/`ingredient`/`item_model_index` NBT fields the current pinned
/// wire format no longer sends - see `crate::session::cache::TrimMaterial`'s doc comment).
fn read_trim_material_registry(
    entries: &[RegistryEntry],
    session: Option<&GeyserSession>,
) -> Vec<(String, i32, TrimMaterial)> {
    let key_id_map: HashMap<Identifier, i32> = HashMap::new();
    entries
        .iter()
        .enumerate()
        .map(|(idx, entry)| {
            let context = RegistryEntryContext::new(entry, &key_id_map, session);
            let resolved = crate::inventory::trim_recipe::read_trim_material(&context);
            let material = TrimMaterial {
                id: String::new(),
                registry_id: 0,
                color: resolved.color,
                trim_item: resolved.item_name,
            };
            (entry.id.clone(), idx as i32, material)
        })
        .collect()
}

/// Reads `minecraft:enchantment` registry entries via `Enchantment::read`.
///
/// Ported from: `RegistryCache.readRegistry` as instantiated for `JavaRegistries.ENCHANTMENT`
/// (`RegistryCache.register(JavaRegistries.ENCHANTMENT, Enchantment::read)`), rather than a
/// hand-rolled per-field parser like the other registries in this file. `Enchantment::read`
/// already exists as a complete, tested port of Java's `Enchantment.read` and captures fields
/// (`effects`, `supported_items`, `anvil_cost`, `exclusive_set`) the ad hoc parsers above don't.
///
/// Extracted from the `"minecraft:enchantment"` match arm in [`JavaRegistryDataTranslator::translate`]
/// so it can be exercised directly in tests without needing a live [`GeyserSession`] (`session`
/// is only used for [`RegistryEntryContext::deserialize_description`], which itself tolerates a
/// missing session - see its doc comment).
fn read_enchantment_registry(
    entries: &[RegistryEntry],
    session: Option<&GeyserSession>,
) -> Vec<(String, i32, Enchantment)> {
    // Build the id -> network ID map the same way Java's `RegistryCache.readRegistry` does
    // (`entryIdMap`), so `RegistryEntryContext::get_network_id` can resolve the `exclusive_set`
    // holder set's entries.
    let key_id_map: HashMap<Identifier, i32> = entries
        .iter()
        .enumerate()
        .filter_map(|(idx, entry)| Identifier::parse(&entry.id).ok().map(|id| (id, idx as i32)))
        .collect();

    // `item_registry`/`enchantment_registry` let `Enchantment::read` tag the
    // `supported_items`/`exclusive_set` GeyserHolderSets with Java's typed registry keys.
    let item_registry = JavaRegistryKey::<Item>::new(
        Identifier::parse(JavaRegistries::ITEM).expect("valid identifier"),
        Arc::new(RegistryCacheLookup),
    );
    let enchantment_registry = JavaRegistryKey::<Enchantment>::new(
        Identifier::parse(JavaRegistries::ENCHANTMENT).expect("valid identifier"),
        Arc::new(RegistryCacheLookup),
    );

    entries
        .iter()
        .enumerate()
        .map(|(idx, entry)| {
            let context = RegistryEntryContext::new(entry, &key_id_map, session);
            let enchantment = Enchantment::read(
                &context,
                item_registry.clone(),
                enchantment_registry.clone(),
            );
            (entry.id.clone(), idx as i32, enchantment)
        })
        .collect()
}

/// Reads `minecraft:instrument` registry entries via `GeyserInstrument::read`.
///
/// Ported from: `RegistryCache.readRegistry` as instantiated for `JavaRegistries.INSTRUMENT`
/// (`RegistryCache.register(JavaRegistries.INSTRUMENT, GeyserInstrument::read)`), same precedent
/// as [`read_enchantment_registry`] above (`GeyserInstrument::read` is a complete port of Java's
/// `GeyserInstrument.read`, unlike the ad hoc per-field parsers elsewhere in this file).
///
/// Extracted from the `"minecraft:instrument"` match arm in
/// [`JavaRegistryDataTranslator::translate`] so it can be exercised directly in tests without
/// needing a live [`GeyserSession`] (`session` is only used for
/// [`RegistryEntryContext::deserialize_description`], which itself tolerates a missing session).
fn read_instrument_registry(
    entries: &[RegistryEntry],
    session: Option<&GeyserSession>,
) -> Vec<(String, i32, GeyserInstrument)> {
    // `GeyserInstrument::read` doesn't need a key_id_map (unlike `Enchantment::read`, which
    // resolves holder-set entries through it), but `RegistryEntryContext::new` still requires
    // one - pass an empty map, matching how a registry with no such needs would use it.
    let key_id_map: HashMap<Identifier, i32> = HashMap::new();

    entries
        .iter()
        .enumerate()
        .map(|(idx, entry)| {
            let context = RegistryEntryContext::new(entry, &key_id_map, session);
            let instrument = GeyserInstrument::read(&context);
            (entry.id.clone(), idx as i32, instrument)
        })
        .collect()
}

/// Parse jukebox song from registry data
///
/// Ported from: org/geysermc/geyser/level/JukeboxSong.java
fn parse_jukebox_song(data: &Option<NbtValue>) -> JukeboxSong {
    // Sound event can be a string or a compound with "sound_id" field
    let sound_event = get_compound(data, "sound_event")
        .and_then(|v| {
            v.as_string().cloned().or_else(|| {
                v.as_compound()
                    .and_then(|c| c.get("sound_id"))
                    .and_then(|v| v.as_string())
                    .cloned()
            })
        })
        .unwrap_or_default();

    // Description is a chat component, extract the key or text
    let description = get_compound(data, "description")
        .and_then(|v| {
            v.as_string().cloned().or_else(|| {
                v.as_compound().and_then(|c| {
                    // Try "translate" first, then "text"
                    c.get("translate")
                        .or_else(|| c.get("text"))
                        .and_then(|v| v.as_string())
                        .cloned()
                })
            })
        })
        .unwrap_or_default();

    JukeboxSong {
        id: String::new(),
        registry_id: 0,
        sound_event,
        description,
    }
}

impl JavaRegistryDataTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaRegistryDataTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::enchantment::BedrockEnchantment;
    use crate::item::enchantment_component::EnchantmentComponent;
    use crate::session::cache::RegistryCache;

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundRegistryDataPacket {
            registry_id: "minecraft:dimension_type".to_string(),
            entries: vec![RegistryEntry {
                id: "minecraft:overworld".to_string(),
                data: None,
            }],
        };
        assert_eq!(packet.entries.len(), 1);
    }

    #[test]
    fn test_parse_dimension_type_default_clock_present() {
        let mut compound = HashMap::new();
        compound.insert(
            "default_clock".to_string(),
            NbtValue::String("minecraft:overworld".to_string()),
        );
        let data = Some(NbtValue::Compound(compound));

        let dim = parse_dimension_type(&data);
        assert_eq!(dim.default_clock, Some("minecraft:overworld".to_string()));
    }

    #[test]
    fn test_parse_dimension_type_default_clock_absent() {
        // No "default_clock" key in the NBT compound at all.
        let data = Some(NbtValue::Compound(HashMap::new()));

        let dim = parse_dimension_type(&data);
        assert_eq!(dim.default_clock, None);
    }

    #[test]
    fn test_parse_dimension_type_no_data_at_all() {
        // A `null` entry (server telling the client to use its built-in default).
        let dim = parse_dimension_type(&None);
        assert_eq!(dim.default_clock, None);
    }

    #[test]
    fn test_world_clock_registry_entries_loaded_via_variant_registry() {
        // Exercises the same storage path `JavaRegistryDataTranslator::translate` uses for the
        // `"minecraft:world_clock"` match arm (a "unit" registry - id<->key only, no data),
        // without needing a live `GeyserSession`.
        let entries = vec![
            RegistryEntry { id: "minecraft:overworld".to_string(), data: None },
            RegistryEntry { id: "minecraft:the_nether".to_string(), data: None },
        ];
        let mapped: Vec<_> = entries
            .iter()
            .enumerate()
            .map(|(idx, entry)| (entry.id.clone(), idx as i32))
            .collect();

        let mut cache = RegistryCache::new();
        cache.load_variant_registry("minecraft:world_clock", mapped);

        assert_eq!(
            cache.variant_registry_id("minecraft:world_clock", "minecraft:overworld"),
            Some(0)
        );
        assert_eq!(
            cache.variant_registry_id("minecraft:world_clock", "minecraft:the_nether"),
            Some(1)
        );
    }

    #[test]
    fn test_sound_variant_registries_loaded_via_variant_registry() {
        // Exercises the same storage path as `test_world_clock_registry_entries_loaded_via_variant_registry`
        // for the new "unit" registries added by upstream commit ee8e3d5c0 (26.1) -
        // `cat`/`pig`/`cow`/`chicken_sound_variant` (plus the pre-existing `wolf_sound_variant`) -
        // registered in Java as `register(JavaRegistries.<X>_SOUND_VARIANT, RegistryReader.UNIT)`.
        for registry in [
            "minecraft:wolf_sound_variant",
            "minecraft:cat_sound_variant",
            "minecraft:pig_sound_variant",
            "minecraft:cow_sound_variant",
            "minecraft:chicken_sound_variant",
        ] {
            let entries = vec![
                RegistryEntry { id: "minecraft:default".to_string(), data: None },
                RegistryEntry { id: "minecraft:other".to_string(), data: None },
            ];
            let mapped: Vec<_> = entries
                .iter()
                .enumerate()
                .map(|(idx, entry)| (entry.id.clone(), idx as i32))
                .collect();

            let mut cache = RegistryCache::new();
            cache.load_variant_registry(registry, mapped);

            assert_eq!(cache.variant_registry_id(registry, "minecraft:default"), Some(0));
            assert_eq!(cache.variant_registry_id(registry, "minecraft:other"), Some(1));
        }
    }

    /// Builds a `minecraft:enchantment` registry entry with the same NBT shape a real server
    /// sends (see `Enchantment.java`'s record fields / `Enchantment::read` in
    /// `item/enchantment/enchantment.rs`).
    fn enchantment_entry(
        id: &str,
        max_level: i32,
        anvil_cost: i32,
        prevent_armor_change: bool,
    ) -> RegistryEntry {
        let mut effects = HashMap::new();
        if prevent_armor_change {
            effects.insert(
                "minecraft:prevent_armor_change".to_string(),
                NbtValue::Compound(HashMap::new()),
            );
        }

        let mut compound = HashMap::new();
        compound.insert("effects".to_string(), NbtValue::Compound(effects));
        compound.insert("max_level".to_string(), NbtValue::Int(max_level));
        compound.insert("anvil_cost".to_string(), NbtValue::Int(anvil_cost));

        RegistryEntry {
            id: id.to_string(),
            data: Some(NbtValue::Compound(compound)),
        }
    }

    #[test]
    fn test_read_enchantment_registry_populates_real_fields() {
        // "minecraft:sharpness" has a Bedrock equivalent (BedrockEnchantment::Sharpness);
        // this synthetic identifier does not, exercising the "no Bedrock mapping" branch of
        // `Enchantment::read` (description gets deserialized instead).
        let entries = vec![
            enchantment_entry("minecraft:sharpness", 5, 1, false),
            enchantment_entry("minecraft:__no_bedrock_mapping__", 1, 4, true),
        ];

        let enchantments = read_enchantment_registry(&entries, None);
        assert_eq!(enchantments.len(), 2);

        let (id, registry_id, sharpness) = &enchantments[0];
        assert_eq!(id, "minecraft:sharpness");
        assert_eq!(*registry_id, 0);
        assert_eq!(sharpness.max_level(), 5);
        assert_eq!(sharpness.anvil_cost(), 1);
        assert_eq!(sharpness.bedrock_enchantment(), Some(BedrockEnchantment::Sharpness));
        assert!(sharpness.effects().is_empty());
        // Has a Bedrock mapping, so no description is deserialized (matches Java: `description
        // only populated if bedrockEnchantment() is null`).
        assert!(sharpness.description().is_none());

        let (id, registry_id, custom) = &enchantments[1];
        assert_eq!(id, "minecraft:__no_bedrock_mapping__");
        assert_eq!(*registry_id, 1);
        assert_eq!(custom.max_level(), 1);
        assert_eq!(custom.anvil_cost(), 4);
        assert_eq!(custom.bedrock_enchantment(), None);
        assert!(custom.effects().contains(&EnchantmentComponent::PreventArmorChange));
        // No live session was passed, so deserialize_description falls back to this sentinel
        // (see `RegistryEntryContext::deserialize_description`) rather than panicking.
        assert_eq!(custom.description(), Some("MISSING GEYSER SESSION"));
    }

    #[test]
    fn test_enchantment_registry_data_reaches_registry_cache() {
        // Exercises the same path `JavaRegistryDataTranslator::translate` runs for a
        // `minecraft:enchantment` packet: `read_enchantment_registry` -> `RegistryCache::
        // load_enchantments`, then reads back through the cache's public lookup methods (what
        // `ItemUtils::get_enchantment_level`/`has_effect` and the enchanting table translator
        // actually call at runtime).
        let entries = vec![
            enchantment_entry("minecraft:sharpness", 5, 1, false),
            enchantment_entry("minecraft:__no_bedrock_mapping__", 1, 4, true),
        ];

        let enchantments = read_enchantment_registry(&entries, None);

        let mut cache = RegistryCache::new();
        cache.load_enchantments(enchantments);

        let sharpness = cache.enchantment("minecraft:sharpness").expect("sharpness registered");
        assert_eq!(sharpness.max_level(), 5);
        assert_eq!(cache.bedrock_enchantment_id(0), BedrockEnchantment::Sharpness.id() as i32);

        let custom = cache
            .enchantment_by_id(1)
            .expect("custom enchantment registered by network id");
        assert!(custom.effects().contains(&EnchantmentComponent::PreventArmorChange));
        // No Bedrock equivalent, so the enchanting table translator (which uses this) should
        // see -1, matching Java Geyser's `RegistryCache` behavior.
        assert_eq!(cache.bedrock_enchantment_id(1), -1);
    }

    #[test]
    fn test_registry_entry_context_null_data_falls_back_instead_of_panicking() {
        // A `null` entry data is a real wire condition (the server telling the client "use
        // your built-in default for this key" - see `RegistryEntryContext::data`'s doc comment).
        // `Enchantment::read` must not panic when it encounters one.
        let entry = RegistryEntry {
            id: "minecraft:sharpness".to_string(),
            data: None,
        };
        let enchantments = read_enchantment_registry(std::slice::from_ref(&entry), None);
        assert_eq!(enchantments.len(), 1);
        let (_, _, enchantment) = &enchantments[0];
        // No fields were present, so everything falls back to its documented default.
        assert_eq!(enchantment.max_level(), 1);
        assert_eq!(enchantment.anvil_cost(), 0);
        assert!(enchantment.effects().is_empty());
    }

    /// Builds a `minecraft:instrument` registry entry with the same NBT shape a real server
    /// sends (see `GeyserInstrument.read`): `sound_event` (string), `range` (float),
    /// `description` (text component).
    fn instrument_entry(id: &str, sound_event: &str, range: f32) -> RegistryEntry {
        let mut compound = HashMap::new();
        compound.insert("sound_event".to_string(), NbtValue::String(sound_event.to_string()));
        compound.insert("range".to_string(), NbtValue::Float(range));
        compound.insert("description".to_string(), NbtValue::String("Ponder Goat Horn".to_string()));

        RegistryEntry {
            id: id.to_string(),
            data: Some(NbtValue::Compound(compound)),
        }
    }

    #[test]
    fn test_read_instrument_registry_populates_real_fields() {
        let entries = vec![
            instrument_entry("minecraft:ponder_goat_horn", "minecraft:ponder_goat_horn", 256.0),
            instrument_entry("minecraft:custom_horn", "minecraft:entity.goat.horn.custom", 128.0),
        ];

        let instruments = read_instrument_registry(&entries, None);
        assert_eq!(instruments.len(), 2);

        let (id, registry_id, ponder) = &instruments[0];
        assert_eq!(id, "minecraft:ponder_goat_horn");
        assert_eq!(*registry_id, 0);
        assert_eq!(ponder.sound_event, "minecraft:ponder_goat_horn");
        assert_eq!(ponder.range, 256.0);
        // Matches a vanilla `BedrockInstrument` java identifier (`ponder_goat_horn`).
        assert_eq!(
            ponder.bedrock_instrument,
            Some(crate::inventory::instrument::BedrockInstrument::Ponder)
        );

        let (_, _, custom) = &instruments[1];
        assert_eq!(custom.sound_event, "minecraft:entity.goat.horn.custom");
        assert_eq!(custom.bedrock_instrument, None);
    }

    #[test]
    fn test_instrument_registry_data_reaches_registry_cache() {
        let entries = vec![
            instrument_entry("minecraft:ponder_goat_horn", "minecraft:ponder_goat_horn", 256.0),
            instrument_entry("minecraft:custom_horn", "minecraft:custom", 128.0),
        ];

        let instruments = read_instrument_registry(&entries, None);

        let mut cache = RegistryCache::new();
        cache.load_instruments(instruments);

        let ponder = cache.instrument("minecraft:ponder_goat_horn").expect("registered");
        assert_eq!(ponder.bedrock_id(), 0); // BedrockInstrument::Ponder.ordinal() == 0

        let by_id = cache.instrument_by_id(1).expect("registered by network id");
        assert_eq!(by_id.sound_event, "minecraft:custom");
        assert_eq!(cache.instrument_count(), 2);
    }
}
