//! Java registry data translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaRegistryDataTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaRegistryDataTranslator.java
//!
//! Handles registry data sent during configuration phase.
//! Loads biomes, dimensions, damage types, and other registry data.

use std::collections::HashMap;

use crate::session::cache::{
    BiomeData, ChatType, DamageType, DimensionType, EnchantmentData, TrimMaterial, TrimPattern,
};
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// A registry entry from the server
#[derive(Debug, Clone)]
pub struct RegistryEntry {
    /// Entry ID (registry key)
    pub id: String,
    /// Entry data (NBT compound)
    pub data: Option<HashMap<String, RegistryValue>>,
}

/// Registry value types
#[derive(Debug, Clone)]
pub enum RegistryValue {
    /// Byte value
    Byte(i8),
    /// Short value
    Short(i16),
    /// Int value
    Int(i32),
    /// Long value
    Long(i64),
    /// Float value
    Float(f32),
    /// Double value
    Double(f64),
    /// String value
    String(String),
    /// List of values
    List(Vec<RegistryValue>),
    /// Compound (nested map)
    Compound(HashMap<String, RegistryValue>),
}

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
            "minecraft:wolf_variant" | "minecraft:painting_variant" | "minecraft:jukebox_song"
            | "minecraft:banner_pattern" => {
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

/// Helper to get a string from registry data
fn get_string(data: &Option<HashMap<String, RegistryValue>>, key: &str) -> String {
    data.as_ref()
        .and_then(|d| d.get(key))
        .and_then(|v| {
            if let RegistryValue::String(s) = v {
                Some(s.clone())
            } else {
                None
            }
        })
        .unwrap_or_default()
}

/// Helper to get an int from registry data
fn get_int(data: &Option<HashMap<String, RegistryValue>>, key: &str) -> i32 {
    data.as_ref()
        .and_then(|d| d.get(key))
        .and_then(|v| match v {
            RegistryValue::Int(i) => Some(*i),
            RegistryValue::Byte(b) => Some(*b as i32),
            RegistryValue::Short(s) => Some(*s as i32),
            _ => None,
        })
        .unwrap_or(0)
}

/// Helper to get an int from registry data with default
fn get_int_or(data: &Option<HashMap<String, RegistryValue>>, key: &str, default: i32) -> i32 {
    data.as_ref()
        .and_then(|d| d.get(key))
        .and_then(|v| match v {
            RegistryValue::Int(i) => Some(*i),
            RegistryValue::Byte(b) => Some(*b as i32),
            RegistryValue::Short(s) => Some(*s as i32),
            _ => None,
        })
        .unwrap_or(default)
}

/// Helper to get a float from registry data
fn get_float(data: &Option<HashMap<String, RegistryValue>>, key: &str) -> f32 {
    data.as_ref()
        .and_then(|d| d.get(key))
        .and_then(|v| match v {
            RegistryValue::Float(f) => Some(*f),
            RegistryValue::Double(d) => Some(*d as f32),
            _ => None,
        })
        .unwrap_or(0.0)
}

/// Helper to get a float from registry data with default
fn get_float_or(data: &Option<HashMap<String, RegistryValue>>, key: &str, default: f32) -> f32 {
    data.as_ref()
        .and_then(|d| d.get(key))
        .and_then(|v| match v {
            RegistryValue::Float(f) => Some(*f),
            RegistryValue::Double(d) => Some(*d as f32),
            _ => None,
        })
        .unwrap_or(default)
}

/// Helper to get a double from registry data
fn get_double(data: &Option<HashMap<String, RegistryValue>>, key: &str) -> f64 {
    data.as_ref()
        .and_then(|d| d.get(key))
        .and_then(|v| match v {
            RegistryValue::Double(d) => Some(*d),
            RegistryValue::Float(f) => Some(*f as f64),
            _ => None,
        })
        .unwrap_or(0.0)
}

/// Helper to get a bool from registry data
fn get_bool(data: &Option<HashMap<String, RegistryValue>>, key: &str) -> bool {
    data.as_ref()
        .and_then(|d| d.get(key))
        .and_then(|v| match v {
            RegistryValue::Byte(b) => Some(*b != 0),
            RegistryValue::Int(i) => Some(*i != 0),
            _ => None,
        })
        .unwrap_or(false)
}

/// Helper to get a long from registry data
fn get_long(data: &Option<HashMap<String, RegistryValue>>, key: &str) -> Option<i64> {
    data.as_ref().and_then(|d| d.get(key)).and_then(|v| match v {
        RegistryValue::Long(l) => Some(*l),
        RegistryValue::Int(i) => Some(*i as i64),
        _ => None,
    })
}

/// Parse dimension type from registry data
fn parse_dimension_type(data: &Option<HashMap<String, RegistryValue>>) -> DimensionType {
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
fn parse_biome_data(data: &Option<HashMap<String, RegistryValue>>) -> BiomeData {
    // Biome effects are nested in "effects" compound
    let effects = data.as_ref().and_then(|d| {
        d.get("effects").and_then(|v| {
            if let RegistryValue::Compound(c) = v {
                Some(c.clone())
            } else {
                None
            }
        })
    });
    let effects_ref = effects.as_ref().map(|e| {
        let mut map = HashMap::new();
        for (k, v) in e {
            map.insert(k.clone(), v.clone());
        }
        map
    });

    BiomeData {
        id: String::new(),
        registry_id: 0,
        bedrock_id: 1, // Will be set when biome is registered
        temperature: get_float_or(data, "temperature", 0.8),
        downfall: get_float_or(data, "downfall", 0.4),
        has_precipitation: get_bool(data, "has_precipitation"),
        fog_color: get_int_or(&effects_ref, "fog_color", 12638463),
        water_color: get_int_or(&effects_ref, "water_color", 4159204),
        water_fog_color: get_int_or(&effects_ref, "water_fog_color", 329011),
        sky_color: get_int_or(&effects_ref, "sky_color", 7907327),
        grass_color_modifier: effects_ref
            .as_ref()
            .and_then(|e| e.get("grass_color_modifier"))
            .and_then(|v| {
                if let RegistryValue::String(s) = v {
                    Some(s.clone())
                } else {
                    None
                }
            }),
        foliage_color: effects_ref
            .as_ref()
            .and_then(|e| e.get("foliage_color"))
            .and_then(|v| {
                if let RegistryValue::Int(i) = v {
                    Some(*i)
                } else {
                    None
                }
            }),
        grass_color: effects_ref
            .as_ref()
            .and_then(|e| e.get("grass_color"))
            .and_then(|v| {
                if let RegistryValue::Int(i) = v {
                    Some(*i)
                } else {
                    None
                }
            }),
    }
}

/// Parse damage type from registry data
fn parse_damage_type(data: &Option<HashMap<String, RegistryValue>>) -> DamageType {
    DamageType {
        id: String::new(),
        registry_id: 0,
        scaling: get_string(data, "scaling"),
        exhaustion: get_float(data, "exhaustion"),
        message_id: get_string(data, "message_id"),
    }
}

/// Parse chat type from registry data
fn parse_chat_type(data: &Option<HashMap<String, RegistryValue>>) -> ChatType {
    // Chat and narration decorations are nested compounds
    let chat_key = data
        .as_ref()
        .and_then(|d| d.get("chat"))
        .and_then(|v| {
            if let RegistryValue::Compound(c) = v {
                c.get("translation_key").and_then(|v| {
                    if let RegistryValue::String(s) = v {
                        Some(s.clone())
                    } else {
                        None
                    }
                })
            } else {
                None
            }
        })
        .unwrap_or_default();

    let narration_key = data
        .as_ref()
        .and_then(|d| d.get("narration"))
        .and_then(|v| {
            if let RegistryValue::Compound(c) = v {
                c.get("translation_key").and_then(|v| {
                    if let RegistryValue::String(s) = v {
                        Some(s.clone())
                    } else {
                        None
                    }
                })
            } else {
                None
            }
        })
        .unwrap_or_default();

    ChatType {
        id: String::new(),
        registry_id: 0,
        chat_translation_key: chat_key,
        narration_translation_key: narration_key,
    }
}

/// Parse trim pattern from registry data
fn parse_trim_pattern(data: &Option<HashMap<String, RegistryValue>>) -> TrimPattern {
    TrimPattern {
        id: String::new(),
        registry_id: 0,
        asset_id: get_string(data, "asset_id"),
        template_item: get_string(data, "template_item"),
        decal: get_bool(data, "decal"),
    }
}

/// Parse trim material from registry data
fn parse_trim_material(data: &Option<HashMap<String, RegistryValue>>) -> TrimMaterial {
    TrimMaterial {
        id: String::new(),
        registry_id: 0,
        asset_name: get_string(data, "asset_name"),
        ingredient: get_string(data, "ingredient"),
        item_model_index: get_float(data, "item_model_index"),
    }
}

/// Parse enchantment from registry data
fn parse_enchantment(data: &Option<HashMap<String, RegistryValue>>) -> EnchantmentData {
    // Description is a chat component, we just extract the key if available
    let description = data
        .as_ref()
        .and_then(|d| d.get("description"))
        .and_then(|v| match v {
            RegistryValue::String(s) => Some(s.clone()),
            RegistryValue::Compound(c) => c.get("translate").and_then(|v| {
                if let RegistryValue::String(s) = v {
                    Some(s.clone())
                } else {
                    None
                }
            }),
            _ => None,
        })
        .unwrap_or_default();

    EnchantmentData {
        id: String::new(),
        registry_id: 0,
        max_level: get_int_or(data, "max_level", 1),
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
