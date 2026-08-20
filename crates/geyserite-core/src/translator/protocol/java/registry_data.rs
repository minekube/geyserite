//! Java registry data translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaRegistryDataTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaRegistryDataTranslator.java
//!
//! Handles registry data sent during configuration phase.
//! Loads biomes, dimensions, damage types, and other registry data.

use nbtx::Value as NbtValue;

use crate::session::cache::{
    BiomeData, ChatDecoration, ChatDecorationParameter, ChatType, DamageType, DimensionType,
    EnchantmentData, JukeboxSong, TrimMaterial, TrimPattern,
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
                let patterns: Vec<_> = packet
                    .entries
                    .iter()
                    .enumerate()
                    .map(|(idx, entry)| {
                        let pattern = parse_trim_pattern(&entry.data);
                        (entry.id.clone(), idx as i32, pattern)
                    })
                    .collect();

                let mut cache = session.registry_cache().write();
                cache.load_trim_patterns(patterns);
            }
            "minecraft:trim_material" => {
                let materials: Vec<_> = packet
                    .entries
                    .iter()
                    .enumerate()
                    .map(|(idx, entry)| {
                        let material = parse_trim_material(&entry.data);
                        (entry.id.clone(), idx as i32, material)
                    })
                    .collect();

                let mut cache = session.registry_cache().write();
                cache.load_trim_materials(materials);
            }
            "minecraft:enchantment" => {
                let enchants: Vec<_> = packet
                    .entries
                    .iter()
                    .enumerate()
                    .map(|(idx, entry)| {
                        let enchant = parse_enchantment(&entry.data);
                        (entry.id.clone(), idx as i32, enchant)
                    })
                    .collect();

                let mut cache = session.registry_cache().write();
                cache.load_enchantments(enchants);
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
            "minecraft:cat_variant"
            | "minecraft:frog_variant"
            | "minecraft:pig_variant"
            | "minecraft:cow_variant"
            | "minecraft:chicken_variant"
            | "minecraft:zombie_nautilus_variant" => {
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
            "minecraft:wolf_variant" | "minecraft:painting_variant"
            | "minecraft:banner_pattern" | "minecraft:instrument" => {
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

    ChatDecoration {
        translation_key,
        parameters,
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

/// Parse trim pattern from registry data
fn parse_trim_pattern(data: &Option<NbtValue>) -> TrimPattern {
    TrimPattern {
        id: String::new(),
        registry_id: 0,
        asset_id: get_string(data, "asset_id"),
        template_item: get_string(data, "template_item"),
        decal: get_bool(data, "decal"),
    }
}

/// Parse trim material from registry data
fn parse_trim_material(data: &Option<NbtValue>) -> TrimMaterial {
    TrimMaterial {
        id: String::new(),
        registry_id: 0,
        asset_name: get_string(data, "asset_name"),
        ingredient: get_string(data, "ingredient"),
        item_model_index: get_float(data, "item_model_index"),
    }
}

/// Parse enchantment from registry data
fn parse_enchantment(data: &Option<NbtValue>) -> EnchantmentData {
    // Description is a chat component, we just extract the key if available
    let description = get_compound(data, "description")
        .and_then(|v| {
            // Try to get from string directly or from translate key
            v.as_string().cloned().or_else(|| {
                v.as_compound()
                    .and_then(|c| c.get("translate"))
                    .and_then(|v| v.as_string())
                    .cloned()
            })
        })
        .unwrap_or_default();

    EnchantmentData {
        id: String::new(),
        registry_id: 0,
        max_level: get_int_or(data, "max_level", 1),
        description,
        // The bedrock_enchantment field is set by RegistryCache::load_enchantments
        // based on the Java identifier when the enchantment is registered
        bedrock_enchantment: None,
    }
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
}
