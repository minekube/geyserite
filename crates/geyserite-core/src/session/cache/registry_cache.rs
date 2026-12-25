//! Registry cache for storing server registry data
//!
//! Ported from: org/geysermc/geyser/session/cache/RegistryCache.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/RegistryCache.java
//!
//! Stores registry data received from the Java server during configuration phase.
//! This includes dimensions, biomes, damage types, chat types, enchantments, etc.

use std::collections::HashMap;

use crate::inventory::instrument::GeyserInstrument;
use crate::item::enchantment::Enchantment;
use crate::registry::BiomeIdentifiers;

/// A dimension type definition from the server
#[derive(Debug, Clone)]
pub struct DimensionType {
    /// Dimension identifier (e.g., "minecraft:overworld")
    pub id: String,
    /// Registry ID (index in list)
    pub registry_id: i32,
    /// Whether this is a piglin-safe dimension
    pub piglin_safe: bool,
    /// Whether natural spawning occurs
    pub natural: bool,
    /// Ambient light level (0.0 to 1.0)
    pub ambient_light: f32,
    /// Fixed time (None = normal day/night cycle)
    pub fixed_time: Option<i64>,
    /// Whether the dimension has infiniburn
    pub infiniburn: String,
    /// Whether this is an ultrawarm dimension (nether)
    pub ultrawarm: bool,
    /// Whether the dimension has a ceiling
    pub has_ceiling: bool,
    /// Whether the dimension has skylight
    pub has_skylight: bool,
    /// Minimum Y coordinate
    pub min_y: i32,
    /// Dimension height
    pub height: i32,
    /// Logical height (for teleportation)
    pub logical_height: i32,
    /// Coordinate scale (nether = 8)
    pub coordinate_scale: f64,
    /// Whether beds work
    pub bed_works: bool,
    /// Whether respawn anchors work
    pub respawn_anchor_works: bool,
    /// Monster spawn light level
    pub monster_spawn_light_level: i32,
    /// Monster spawn block light limit
    pub monster_spawn_block_light_limit: i32,
    /// The resource key (e.g. `"minecraft:overworld"`) of this dimension's default clock, or
    /// `None` if the dimension doesn't declare one.
    ///
    /// Added in upstream commit ee8e3d5c0 (26.1) as part of Minecraft's client-side clock
    /// rework (arbitrary server-defined per-dimension clocks, not just the day-night cycle).
    /// Matches Java's `JavaDimension.defaultClock()` (`RegistryCache.register(
    /// JavaRegistries.DIMENSION_TYPE, JavaDimension::read)`). `JavaSetTimeTranslator` uses this
    /// to pick which entry of `ClientboundSetTimePacket.getClockUpdates()` applies to the
    /// player's current dimension - see `crate::translator::protocol::java::set_time`.
    pub default_clock: Option<String>,
}

impl Default for DimensionType {
    fn default() -> Self {
        Self {
            id: "minecraft:overworld".to_string(),
            registry_id: 0,
            piglin_safe: false,
            natural: true,
            ambient_light: 0.0,
            fixed_time: None,
            infiniburn: "#minecraft:infiniburn_overworld".to_string(),
            ultrawarm: false,
            has_ceiling: false,
            has_skylight: true,
            min_y: -64,
            height: 384,
            logical_height: 384,
            coordinate_scale: 1.0,
            bed_works: true,
            respawn_anchor_works: false,
            monster_spawn_light_level: 0,
            monster_spawn_block_light_limit: 0,
            default_clock: None,
        }
    }
}

/// A biome definition from the server
#[derive(Debug, Clone)]
pub struct BiomeData {
    /// Biome identifier (e.g., "minecraft:plains")
    pub id: String,
    /// Registry ID (index in list)
    pub registry_id: i32,
    /// Bedrock biome ID (translated from Java identifier)
    pub bedrock_id: i32,
    /// Temperature (affects grass/foliage color)
    pub temperature: f32,
    /// Downfall (affects grass/foliage color)
    pub downfall: f32,
    /// Whether it snows instead of rains
    pub has_precipitation: bool,
    /// Fog color (RGB)
    pub fog_color: i32,
    /// Water color (RGB)
    pub water_color: i32,
    /// Water fog color (RGB)
    pub water_fog_color: i32,
    /// Sky color (RGB)
    pub sky_color: i32,
    /// Grass color modifier
    pub grass_color_modifier: Option<String>,
    /// Custom foliage color
    pub foliage_color: Option<i32>,
    /// Custom grass color
    pub grass_color: Option<i32>,
}

impl Default for BiomeData {
    fn default() -> Self {
        Self {
            id: "minecraft:plains".to_string(),
            registry_id: 0,
            bedrock_id: 1, // Default plains biome ID in Bedrock
            temperature: 0.8,
            downfall: 0.4,
            has_precipitation: true,
            fog_color: 12638463,
            water_color: 4159204,
            water_fog_color: 329011,
            sky_color: 7907327,
            grass_color_modifier: None,
            foliage_color: None,
            grass_color: None,
        }
    }
}

/// A damage type definition
#[derive(Debug, Clone)]
pub struct DamageType {
    /// Damage type identifier (e.g., "minecraft:fall")
    pub id: String,
    /// Registry ID
    pub registry_id: i32,
    /// Scaling type (never, when_caused_by_living_non_player, always)
    pub scaling: String,
    /// Exhaustion amount
    pub exhaustion: f32,
    /// Message ID for death messages
    pub message_id: String,
    /// Java's damage-type `effects` field (e.g. "burning", "drowning", "freezing", "poking"),
    /// used to select a Bedrock `EntityDamageCause` for the hurt sound/animation.
    ///
    /// Ported from: `JavaDamageEventTranslator.readDamageCause` (upstream commit e17b0ec10,
    /// "Map Java damage types to Bedrock damage causes for correct hurt sounds").
    pub effects: String,
}

/// Parameters for chat type decoration
///
/// These specify which components are used as arguments for the translation key.
/// Ported from: org.geysermc.mcprotocollib.protocol.data.game.chat.ChatTypeDecoration.Parameter
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChatDecorationParameter {
    /// The message content
    Content,
    /// The sender's name
    Sender,
    /// The target's name (for whispers)
    Target,
}

impl ChatDecorationParameter {
    /// Parse from string (as sent in registry data)
    pub fn from_str(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "content" => Some(Self::Content),
            "sender" => Some(Self::Sender),
            "target" => Some(Self::Target),
            _ => None,
        }
    }
}

/// A chat type decoration (formatting pattern)
#[derive(Debug, Clone, Default)]
pub struct ChatDecoration {
    /// Translation key (e.g., "chat.type.text" = "<%s> %s")
    pub translation_key: String,
    /// Parameters used as arguments for the translation
    pub parameters: Vec<ChatDecorationParameter>,
    /// The style of the whole message, as the JSON object of a text component
    pub style: serde_json::Map<String, serde_json::Value>,
}

impl ChatDecoration {
    /// The message as a text component
    ///
    /// Ported from: `MessageTranslator.handleChatPacket`
    pub fn decorate(&self, message: &str, sender: &str, target: Option<&str>) -> String {
        use ChatDecorationParameter::{Content, Sender, Target};
        let json = |component: &str| {
            serde_json::from_str(component).unwrap_or_else(|_| component.to_string().into())
        };
        let arguments: Vec<serde_json::Value> =
            [(Target, target.unwrap_or(r#""""#)), (Sender, sender), (Content, message)]
                .into_iter()
                .filter(|(parameter, _)| self.parameters.contains(parameter))
                .map(|(_, component)| json(component))
                .collect();
        let mut component = self.style.clone();
        component.insert("translate".to_string(), self.translation_key.clone().into());
        component.insert("with".to_string(), arguments.into());
        serde_json::Value::Object(component).to_string()
    }
}

/// Ported from: `ChatDecoration.getStyle`
pub fn chat_style(style: &nbtx::Value) -> serde_json::Map<String, serde_json::Value> {
    let json = geyserite_protocol_java::data::NbtComponentSerializer::tag_component_to_json(style);
    serde_json::from_str(&json).unwrap_or_default()
}

/// A chat type definition
#[derive(Debug, Clone)]
pub struct ChatType {
    /// Chat type identifier (e.g., "minecraft:chat")
    pub id: String,
    /// Registry ID
    pub registry_id: i32,
    /// Chat decoration (for display)
    pub chat: ChatDecoration,
    /// Narration decoration (for accessibility)
    pub narration: ChatDecoration,
}

/// A trim pattern definition.
///
/// Ported from: the return value of `TrimRecipe.readTrimPattern(RegistryEntryContext)` -
/// `org.cloudburstmc.protocol.bedrock.data.TrimPattern(String patternId, String key)`. Note the
/// wire-format `minecraft:trim_pattern` registry entry itself no longer carries `asset_id`/
/// `template_item`/`decal` NBT fields as of the currently-pinned `upstream/GeyserMC/MCProtocolLib`
/// source - `readTrimPattern` reads *nothing* from `context.data()` at all, deriving everything
/// from `context.id()` plus an `ItemMapping` lookup (see `crate::inventory::trim_recipe`).
#[derive(Debug, Clone)]
pub struct TrimPattern {
    /// The registry key (e.g. "coast", not "minecraft:coast" - `Key.asMinimalString()`).
    pub id: String,
    /// Registry (network) ID
    pub registry_id: i32,
    /// Bedrock identifier of the `<key>_armor_trim_smithing_template` item (the Bedrock
    /// `TrimPattern.patternId`/`item_name` wire field - the name `template_item` is kept from
    /// before this doc comment for call-site stability).
    pub template_item: String,
}

/// A trim material definition.
///
/// Ported from: the return value of `TrimRecipe.readTrimMaterial(RegistryEntryContext)` -
/// `org.cloudburstmc.protocol.bedrock.data.TrimMaterial(String materialId, String color, String
/// itemName)`. Note the wire-format `minecraft:trim_material` registry entry itself no longer
/// carries `asset_name`/`ingredient`/`item_model_index` NBT fields as of the currently-pinned
/// `upstream/GeyserMC/MCProtocolLib` source - `readTrimMaterial` only reads `description` from
/// `context.data()` (for `color`); see `crate::inventory::trim_recipe`.
#[derive(Debug, Clone)]
pub struct TrimMaterial {
    /// The registry key (e.g. "amethyst", not "minecraft:amethyst" - `Key.asMinimalString()`).
    pub id: String,
    /// Registry (network) ID
    pub registry_id: i32,
    /// Legacy Bedrock color code (e.g. `"§7"`), derived from the registry entry's `description`
    /// text component's root style color - see `crate::inventory::trim_recipe::read_trim_material`.
    pub color: String,
    /// Bedrock identifier of the item that "provides" this trim material (e.g.
    /// `"minecraft:iron_ingot"` for the `iron` material) - resolved via
    /// `TrimRecipe.materialProviders()`, currently always `ItemMapping::air()`'s identifier
    /// pending a separate, out-of-scope port (see `crate::inventory::trim_recipe`'s doc
    /// comment). The name `trim_item` matches Java's local variable `trimItem`.
    pub trim_item: String,
}

/// A jukebox song definition
///
/// Ported from: org/geysermc/geyser/level/JukeboxSong.java
#[derive(Debug, Clone)]
pub struct JukeboxSong {
    /// Song identifier (e.g., "minecraft:13")
    pub id: String,
    /// Registry ID
    pub registry_id: i32,
    /// Sound event identifier (e.g., "minecraft:music_disc.13")
    pub sound_event: String,
    /// Description text (e.g., "C418 - 13")
    pub description: String,
}

/// Registry cache storing server-sent registry data
#[derive(Debug, Default)]
pub struct RegistryCache {
    /// Dimension types by identifier
    dimensions: HashMap<String, DimensionType>,
    /// Dimension types by registry ID
    dimensions_by_id: HashMap<i32, String>,

    /// Biomes by identifier
    biomes: HashMap<String, BiomeData>,
    /// Biomes by registry ID
    biomes_by_id: HashMap<i32, String>,

    /// Damage types by identifier
    damage_types: HashMap<String, DamageType>,
    /// Damage types by registry ID
    damage_types_by_id: HashMap<i32, String>,

    /// Chat types by identifier
    chat_types: HashMap<String, ChatType>,
    /// Chat types by registry ID
    chat_types_by_id: HashMap<i32, String>,

    /// Trim patterns by identifier
    trim_patterns: HashMap<String, TrimPattern>,
    /// Trim patterns by registry ID
    trim_patterns_by_id: HashMap<i32, String>,

    /// Trim materials by identifier
    trim_materials: HashMap<String, TrimMaterial>,
    /// Trim materials by registry ID
    trim_materials_by_id: HashMap<i32, String>,

    /// Enchantments by identifier
    ///
    /// Stores `crate::item::enchantment::Enchantment` directly (rather than a lighter-weight
    /// cache-local struct like the other registries here) because it's populated via
    /// `Enchantment::read`, the same `RegistryEntryContext`-based reader Java registers for
    /// `JavaRegistries.ENCHANTMENT` (see `RegistryCache.java`'s static initializer:
    /// `register(JavaRegistries.ENCHANTMENT, Enchantment::read)`).
    enchantments: HashMap<String, Enchantment>,
    /// Enchantments by registry ID
    enchantments_by_id: HashMap<i32, String>,

    /// Jukebox songs by identifier
    jukebox_songs: HashMap<String, JukeboxSong>,
    /// Jukebox songs by registry ID
    jukebox_songs_by_id: HashMap<i32, String>,

    /// `minecraft:instrument` registry entries (goat horn instruments) by identifier.
    ///
    /// Ported from: `org/geysermc/geyser/session/cache/RegistryCache.java`'s
    /// `register(JavaRegistries.INSTRUMENT, GeyserInstrument::read)` entry - stores the real
    /// `GeyserInstrument` value directly (same precedent as `enchantments` above, rather than a
    /// lighter-weight cache-local struct like `TrimMaterial`/`TrimPattern`), since
    /// `GeyserInstrument::read` already produces exactly the type Java's
    /// `JavaRegistry<GeyserInstrument>` stores.
    instruments: HashMap<String, GeyserInstrument>,
    /// Instruments by registry (network) ID
    instruments_by_id: HashMap<i32, String>,

    /// Generic "variant" registries (`minecraft:cat_variant`, `minecraft:pig_variant`, etc.),
    /// keyed by registry identifier, then by the registry entry's network ID (its position in
    /// the `ClientboundRegistryDataPacket` entry list), storing just the entry's own
    /// identifier (e.g. `"minecraft:black"`).
    ///
    /// Ported from: `org/geysermc/geyser/session/cache/RegistryCache.java`'s per-registry
    /// `SimpleJavaRegistry` maps for `JavaRegistries.CAT_VARIANT`/`FROG_VARIANT`/
    /// `PIG_VARIANT`/`COW_VARIANT`/`CHICKEN_VARIANT`/`ZOMBIE_NAUTILUS_VARIANT`. Java resolves
    /// these into a typed `BuiltInVariant` immediately via a `RegistryReader`
    /// (`VariantHolder.reader()`); we instead store just the raw identifier and let
    /// `crate::entity::variant::resolve_variant_ordinal` do the matching, since our port
    /// dispatches entity metadata through free functions rather than per-species objects.
    variant_registries: HashMap<String, HashMap<i32, String>>,
}

impl RegistryCache {
    /// Create a new empty registry cache
    pub fn new() -> Self {
        Self::default()
    }

    /// Clear all cached data (for reconnection)
    pub fn clear(&mut self) {
        self.dimensions.clear();
        self.dimensions_by_id.clear();
        self.biomes.clear();
        self.biomes_by_id.clear();
        self.damage_types.clear();
        self.damage_types_by_id.clear();
        self.chat_types.clear();
        self.chat_types_by_id.clear();
        self.trim_patterns.clear();
        self.trim_patterns_by_id.clear();
        self.trim_materials.clear();
        self.trim_materials_by_id.clear();
        self.enchantments.clear();
        self.enchantments_by_id.clear();
        self.jukebox_songs.clear();
        self.jukebox_songs_by_id.clear();
        self.instruments.clear();
        self.instruments_by_id.clear();
        self.variant_registries.clear();
    }

    // ==================== Dimension Types ====================

    /// Load dimension types from registry entries
    pub fn load_dimensions(&mut self, entries: Vec<(String, i32, DimensionType)>) {
        self.dimensions.clear();
        self.dimensions_by_id.clear();
        for (id, registry_id, mut dim) in entries {
            dim.id = id.clone();
            dim.registry_id = registry_id;
            self.dimensions_by_id.insert(registry_id, id.clone());
            self.dimensions.insert(id, dim);
        }
        tracing::debug!("Loaded {} dimension types", self.dimensions.len());
    }

    /// Get a dimension type by identifier
    pub fn dimension(&self, id: &str) -> Option<&DimensionType> {
        self.dimensions.get(id)
    }

    /// Get a dimension type by registry ID
    pub fn dimension_by_id(&self, id: i32) -> Option<&DimensionType> {
        self.dimensions_by_id
            .get(&id)
            .and_then(|name| self.dimensions.get(name))
    }

    /// Get all dimension types
    pub fn dimensions(&self) -> &HashMap<String, DimensionType> {
        &self.dimensions
    }

    // ==================== Biomes ====================

    /// Load biomes from registry entries
    ///
    /// Automatically looks up the Bedrock biome ID from the static BiomeIdentifiers registry.
    pub fn load_biomes(&mut self, entries: Vec<(String, i32, BiomeData)>) {
        self.biomes.clear();
        self.biomes_by_id.clear();
        for (id, registry_id, mut biome) in entries {
            biome.id = id.clone();
            biome.registry_id = registry_id;
            // Look up the Bedrock biome ID from the static mappings. Unmapped identifiers get
            // BiomeIdentifiers::UNKNOWN_BIOME (-1), not silently 0 (ocean) - bedrock_biome_id()
            // resolves that sentinel to a dimension-appropriate fallback at translate time
            // instead of baking "ocean" in here regardless of dimension.
            biome.bedrock_id = BiomeIdentifiers::get_bedrock_id_or_unknown(&id);
            self.biomes_by_id.insert(registry_id, id.clone());
            self.biomes.insert(id, biome);
        }
        tracing::debug!("Loaded {} biomes", self.biomes.len());
    }

    /// Get a biome by identifier
    pub fn biome(&self, id: &str) -> Option<&BiomeData> {
        self.biomes.get(id)
    }

    /// Get a biome by registry ID
    pub fn biome_by_id(&self, id: i32) -> Option<&BiomeData> {
        self.biomes_by_id
            .get(&id)
            .and_then(|name| self.biomes.get(name))
    }

    /// Get all biomes
    pub fn biomes(&self) -> &HashMap<String, BiomeData> {
        &self.biomes
    }

    /// Get the Bedrock biome ID for a Java registry ID
    ///
    /// This is used by the chunk translator to convert biome data.
    /// Returns 0 (ocean) as default if no mapping is found.
    /// Resolves a Java biome network ID to a Bedrock biome ID, never returning an unmapped/
    /// invalid one. `current_bedrock_dimension` is the session's current Bedrock dimension ID
    /// (`GeyserSession::bedrock_dimension()`), used to pick a dimension-appropriate fallback
    /// (nether_wastes/the_end/ocean) for biomes that couldn't be mapped, instead of always
    /// defaulting to ocean regardless of dimension.
    ///
    /// Ported from: `BiomeTranslator.bedrockBiomeId(GeyserSession, JavaRegistry, int)` (upstream
    /// commit 001b7ce3b).
    pub fn bedrock_biome_id(&self, java_registry_id: i32, current_bedrock_dimension: i32) -> i32 {
        let bedrock_id = (java_registry_id >= 0)
            .then(|| self.biome_by_id(java_registry_id))
            .flatten()
            .map(|b| b.bedrock_id);
        match bedrock_id {
            Some(id) if id != BiomeIdentifiers::UNKNOWN_BIOME => id,
            _ => BiomeIdentifiers::fallback_biome_id(current_bedrock_dimension),
        }
    }

    // ==================== Damage Types ====================

    /// Load damage types from registry entries
    pub fn load_damage_types(&mut self, entries: Vec<(String, i32, DamageType)>) {
        self.damage_types.clear();
        self.damage_types_by_id.clear();
        for (id, registry_id, mut damage) in entries {
            damage.id = id.clone();
            damage.registry_id = registry_id;
            self.damage_types_by_id.insert(registry_id, id.clone());
            self.damage_types.insert(id, damage);
        }
        tracing::debug!("Loaded {} damage types", self.damage_types.len());
    }

    /// Get a damage type by identifier
    pub fn damage_type(&self, id: &str) -> Option<&DamageType> {
        self.damage_types.get(id)
    }

    /// Get a damage type by registry ID
    pub fn damage_type_by_id(&self, id: i32) -> Option<&DamageType> {
        self.damage_types_by_id
            .get(&id)
            .and_then(|name| self.damage_types.get(name))
    }

    // ==================== Chat Types ====================

    /// Load chat types from registry entries
    pub fn load_chat_types(&mut self, entries: Vec<(String, i32, ChatType)>) {
        self.chat_types.clear();
        self.chat_types_by_id.clear();
        for (id, registry_id, mut chat) in entries {
            chat.id = id.clone();
            chat.registry_id = registry_id;
            self.chat_types_by_id.insert(registry_id, id.clone());
            self.chat_types.insert(id, chat);
        }
        tracing::debug!("Loaded {} chat types", self.chat_types.len());
    }

    /// Get a chat type by identifier
    pub fn chat_type(&self, id: &str) -> Option<&ChatType> {
        self.chat_types.get(id)
    }

    /// Get a chat type by registry ID
    pub fn chat_type_by_id(&self, id: i32) -> Option<&ChatType> {
        self.chat_types_by_id
            .get(&id)
            .and_then(|name| self.chat_types.get(name))
    }

    // ==================== Trim Patterns ====================

    /// Load trim patterns from registry entries
    pub fn load_trim_patterns(&mut self, entries: Vec<(String, i32, TrimPattern)>) {
        self.trim_patterns.clear();
        self.trim_patterns_by_id.clear();
        for (id, registry_id, mut pattern) in entries {
            pattern.id = id.clone();
            pattern.registry_id = registry_id;
            self.trim_patterns_by_id.insert(registry_id, id.clone());
            self.trim_patterns.insert(id, pattern);
        }
        tracing::debug!("Loaded {} trim patterns", self.trim_patterns.len());
    }

    /// Get all trim patterns
    pub fn trim_patterns(&self) -> &HashMap<String, TrimPattern> {
        &self.trim_patterns
    }

    /// Get a trim pattern by registry (network) ID.
    ///
    /// Matches Java's `session.getRegistryCache().registry(JavaRegistries.TRIM_PATTERN).byId(id)`
    /// (see `ArmorItem.translateComponentsToBedrock`).
    pub fn trim_pattern_by_id(&self, id: i32) -> Option<&TrimPattern> {
        self.trim_patterns_by_id
            .get(&id)
            .and_then(|name| self.trim_patterns.get(name))
    }

    // ==================== Trim Materials ====================

    /// Load trim materials from registry entries
    pub fn load_trim_materials(&mut self, entries: Vec<(String, i32, TrimMaterial)>) {
        self.trim_materials.clear();
        self.trim_materials_by_id.clear();
        for (id, registry_id, mut material) in entries {
            material.id = id.clone();
            material.registry_id = registry_id;
            self.trim_materials_by_id.insert(registry_id, id.clone());
            self.trim_materials.insert(id, material);
        }
        tracing::debug!("Loaded {} trim materials", self.trim_materials.len());
    }

    /// Get all trim materials
    pub fn trim_materials(&self) -> &HashMap<String, TrimMaterial> {
        &self.trim_materials
    }

    /// Get a trim material by registry (network) ID.
    ///
    /// Matches Java's `session.getRegistryCache().registry(JavaRegistries.TRIM_MATERIAL).byId(id)`
    /// (see `ArmorItem.translateComponentsToBedrock`).
    pub fn trim_material_by_id(&self, id: i32) -> Option<&TrimMaterial> {
        self.trim_materials_by_id
            .get(&id)
            .and_then(|name| self.trim_materials.get(name))
    }

    // ==================== Enchantments ====================

    /// The identifiers of all enchantments, in the order of the server
    pub fn enchantment_identifiers(&self) -> Vec<String> {
        let mut entries: Vec<_> = self.enchantments_by_id.iter().collect();
        entries.sort_unstable();
        entries.into_iter().map(|(_, identifier)| identifier.clone()).collect()
    }

    /// Load enchantments from registry entries
    ///
    /// The `bedrock_enchantment` field is resolved by `Enchantment::read` itself (by Java
    /// identifier, matching `Enchantment.read`'s `BedrockEnchantment.getByJavaIdentifier` call),
    /// so unlike the other `load_*` methods here there's no post-processing to do.
    pub fn load_enchantments(&mut self, entries: Vec<(String, i32, Enchantment)>) {
        self.enchantments.clear();
        self.enchantments_by_id.clear();
        for (id, registry_id, enchant) in entries {
            self.enchantments_by_id.insert(registry_id, id.clone());
            self.enchantments.insert(id, enchant);
        }
        tracing::debug!("Loaded {} enchantments", self.enchantments.len());
    }

    /// Get an enchantment by identifier
    pub fn enchantment(&self, id: &str) -> Option<&Enchantment> {
        self.enchantments.get(id)
    }

    /// Get an enchantment by registry ID
    pub fn enchantment_by_id(&self, id: i32) -> Option<&Enchantment> {
        self.enchantments_by_id
            .get(&id)
            .and_then(|name| self.enchantments.get(name))
    }

    /// Get the Bedrock enchantment ID for a Java registry ID
    ///
    /// Returns -1 if no Bedrock equivalent exists, matching Java Geyser behavior.
    /// Used by the enchanting table translator.
    pub fn bedrock_enchantment_id(&self, java_registry_id: i32) -> i32 {
        self.enchantment_by_id(java_registry_id)
            .and_then(|e| e.bedrock_enchantment())
            .map(|e| e.id() as i32)
            .unwrap_or(-1)
    }

    /// The other direction of `bedrock_enchantment_id`
    pub fn java_enchantment_id(&self, bedrock_id: i32) -> Option<i32> {
        self.enchantments_by_id
            .keys()
            .copied()
            .find(|id| self.bedrock_enchantment_id(*id) == bedrock_id)
    }

    // ==================== Instruments (goat horns) ====================

    /// Load `minecraft:instrument` registry entries.
    ///
    /// Ported from: `RegistryCache.register(JavaRegistries.INSTRUMENT, GeyserInstrument::read)`.
    /// Like `load_enchantments`, no post-processing is needed: `GeyserInstrument::read` already
    /// produces the complete value.
    pub fn load_instruments(&mut self, entries: Vec<(String, i32, GeyserInstrument)>) {
        self.instruments.clear();
        self.instruments_by_id.clear();
        for (id, registry_id, instrument) in entries {
            self.instruments_by_id.insert(registry_id, id.clone());
            self.instruments.insert(id, instrument);
        }
        tracing::debug!("Loaded {} instruments", self.instruments.len());
    }

    /// Get an instrument by identifier
    pub fn instrument(&self, id: &str) -> Option<&GeyserInstrument> {
        self.instruments.get(id)
    }

    /// Get an instrument by registry (network) ID.
    ///
    /// Matches Java's `session.getRegistryCache().registry(JavaRegistries.INSTRUMENT).byId(id)`
    /// (see `GeyserInstrument.fromComponent`/`bedrockIdToJava`).
    pub fn instrument_by_id(&self, id: i32) -> Option<&GeyserInstrument> {
        self.instruments_by_id
            .get(&id)
            .and_then(|name| self.instruments.get(name))
    }

    /// Number of loaded instruments (used by `GeyserInstrument::bedrock_id_to_java`, which
    /// iterates `0..instruments.values().size()` in Java).
    pub fn instrument_count(&self) -> usize {
        self.instruments.len()
    }

    // ==================== Jukebox Songs ====================

    /// Load jukebox songs from registry entries
    pub fn load_jukebox_songs(&mut self, entries: Vec<(String, i32, JukeboxSong)>) {
        self.jukebox_songs.clear();
        self.jukebox_songs_by_id.clear();
        for (id, registry_id, mut song) in entries {
            song.id = id.clone();
            song.registry_id = registry_id;
            self.jukebox_songs_by_id.insert(registry_id, id.clone());
            self.jukebox_songs.insert(id, song);
        }
        tracing::debug!("Loaded {} jukebox songs", self.jukebox_songs.len());
    }

    /// Get a jukebox song by identifier
    pub fn jukebox_song(&self, id: &str) -> Option<&JukeboxSong> {
        self.jukebox_songs.get(id)
    }

    /// Get a jukebox song by registry ID
    pub fn jukebox_song_by_id(&self, id: i32) -> Option<&JukeboxSong> {
        self.jukebox_songs_by_id
            .get(&id)
            .and_then(|name| self.jukebox_songs.get(name))
    }

    /// Get all jukebox songs
    pub fn jukebox_songs(&self) -> &HashMap<String, JukeboxSong> {
        &self.jukebox_songs
    }

    // ==================== Variant Registries ====================
    //
    // Ported from: the per-registry `SimpleJavaRegistry` maps `RegistryCache.java` builds for
    // `JavaRegistries.CAT_VARIANT`/`FROG_VARIANT`/`PIG_VARIANT`/`COW_VARIANT`/
    // `CHICKEN_VARIANT`/`ZOMBIE_NAUTILUS_VARIANT`.

    /// Loads a "variant" registry (e.g. `minecraft:cat_variant`) - just the network ID -> entry
    /// identifier mapping. The network ID is the entry's position in the
    /// `ClientboundRegistryDataPacket` entry list, matching how Java's `Entity` metadata sends
    /// these as a plain registry index (see `RegistryCache.readRegistry`'s `entryIdMap`).
    pub fn load_variant_registry(&mut self, registry_id: &str, entries: Vec<(String, i32)>) {
        let map: HashMap<i32, String> = entries.into_iter().map(|(id, idx)| (idx, id)).collect();
        tracing::debug!("Loaded {} entries for variant registry {}", map.len(), registry_id);
        self.variant_registries.insert(registry_id.to_string(), map);
    }

    /// Gets the identifier of a variant registry entry by its network ID (e.g.
    /// `variant_registry_entry("minecraft:cat_variant", 1)` -> `Some("minecraft:black")`).
    pub fn variant_registry_entry(&self, registry_id: &str, java_id: i32) -> Option<&str> {
        self.variant_registries
            .get(registry_id)?
            .get(&java_id)
            .map(|s| s.as_str())
    }

    /// Gets the network ID of a variant registry entry by its identifier (the reverse of
    /// [`Self::variant_registry_entry`]), e.g.
    /// `variant_registry_id("minecraft:world_clock", "minecraft:overworld")` -> `Some(0)`.
    ///
    /// Ported from: `JavaRegistryKey.networkId(GeyserSession, Key)`
    /// (`org/geysermc/geyser/session/cache/registry/JavaRegistryKey.java`), as used by
    /// `JavaSetTimeTranslator` for `JavaRegistries.WORLD_CLOCK.networkId(session, defaultClock)`.
    /// Java builds a `Map<Key, Integer>` once per registry load for this; this port does a
    /// linear scan instead since these "unit" registries (currently just `minecraft:world_clock`)
    /// have very few entries.
    pub fn variant_registry_id(&self, registry_id: &str, key: &str) -> Option<i32> {
        self.variant_registries
            .get(registry_id)?
            .iter()
            .find_map(|(id, entry_key)| (entry_key == key).then_some(*id))
    }

    /// Returns the network ID of `registry_id`'s single entry, or `None` if it has zero or more
    /// than one entry.
    ///
    /// Ported from: `JavaSetTimeTranslator.defaultClockId`'s fallback -
    /// `clockRegistry.entries().size() == 1` - used when a dimension declares no default clock
    /// but the `minecraft:world_clock` registry only has one clock to begin with.
    pub fn single_variant_registry_id(&self, registry_id: &str) -> Option<i32> {
        let registry = self.variant_registries.get(registry_id)?;
        if registry.len() == 1 {
            registry.keys().next().copied()
        } else {
            None
        }
    }

    // ==================== Resolvable component registry dispatch ====================

    /// Resolves `reference_key`'s network (registry) ID within the Java registry identified by
    /// `registry_key` (e.g. `resolvable_network_id("minecraft:trim_material",
    /// "minecraft:redstone")`), or `-1` if the registry isn't one this port stores data-driven
    /// entries for, or the reference isn't found in it.
    ///
    /// Ported from: `JavaRegistryKey.networkId(JavaRegistryProvider, Key)`
    /// (`org/geysermc/geyser/session/cache/registry/JavaRegistryKey.java`), which Java reaches by
    /// first resolving `registry_key` to a `JavaRegistryKey<?>` via `JavaRegistries.fromKey(...)`
    /// and then calling `.networkId(registries, key)` on it. This port has no generic
    /// `JavaRegistryKey<T>`/registry-of-registries abstraction (`java_registries.rs`'s constants
    /// are documented unused scaffolding), so the dispatch is a `match` on the registry key
    /// string instead, covering every Java registry this `RegistryCache` actually stores
    /// data-driven entries for.
    ///
    /// `minecraft:trim_material`/`minecraft:trim_pattern` are looked up via
    /// [`crate::inventory::trim_recipe::as_minimal_string`] first, since (unlike every other
    /// registry here) those two are stored keyed by `Key.asMinimalString()` rather than the full
    /// key - see their struct doc comments.
    ///
    /// Used by [`crate::item::resolvable_component::ResolvableComponent::resolve`] to resolve
    /// `resolvable_item_data_components.json` entries (Java 26.2's generalized
    /// `ResolvableComponent` system - see that module's doc comment) once a session's registry
    /// data is available.
    ///
    /// Registries this port doesn't (yet) store data-driven entries for - e.g.
    /// `minecraft:banner_pattern`, `minecraft:painting_variant`, `minecraft:dialog` - fall
    /// through to `-1`, matching how an unresolved/empty `JavaRegistryProvider` entry lookup
    /// behaves in Java, rather than guessing at a value.
    pub fn resolvable_network_id(&self, registry_key: &str, reference_key: &str) -> i32 {
        use crate::inventory::trim_recipe::as_minimal_string;

        let id = match registry_key {
            "minecraft:trim_material" => self
                .trim_materials
                .get(&as_minimal_string(reference_key))
                .map(|m| m.registry_id),
            "minecraft:trim_pattern" => self
                .trim_patterns
                .get(&as_minimal_string(reference_key))
                .map(|p| p.registry_id),
            "minecraft:damage_type" => self.damage_types.get(reference_key).map(|d| d.registry_id),
            "minecraft:chat_type" => self.chat_types.get(reference_key).map(|c| c.registry_id),
            "minecraft:dimension_type" => self.dimensions.get(reference_key).map(|d| d.registry_id),
            "minecraft:worldgen/biome" => self.biomes.get(reference_key).map(|b| b.registry_id),
            "minecraft:jukebox_song" => self.jukebox_songs.get(reference_key).map(|s| s.registry_id),
            // Enchantments/instruments don't store their own registry ID on the value struct
            // (see their struct doc comments), so reverse-scan the by-id map - same convention
            // `variant_registry_id` above already uses for "unit" registries.
            "minecraft:enchantment" => self
                .enchantments_by_id
                .iter()
                .find_map(|(id, key)| (key == reference_key).then_some(*id)),
            "minecraft:instrument" => self
                .instruments_by_id
                .iter()
                .find_map(|(id, key)| (key == reference_key).then_some(*id)),
            // Every other data-driven registry this port supports (cat/frog/wolf/pig/cow/
            // chicken/zombie_nautilus variant, world_clock, ...) is stored in the generic
            // "variant registry" bucket, keyed by the full registry key string.
            _ => self.variant_registry_id(registry_key, reference_key),
        };
        id.unwrap_or(-1)
    }
}

/// Unit type for registry loading without data
///
/// Ported from: org/geysermc/geyser/session/cache/registry/RegistryUnit.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/registry/RegistryUnit.java
///
/// Used with `RegistryCache::RegistryReader::UNIT` to load registries without loading any data.
/// This is usually done when registries need to be loaded to make ID->key or key->ID conversions,
/// but actual data isn't needed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RegistryUnit;

/// Registry entry data with ID, key, and value
///
/// Ported from: org/geysermc/geyser/session/cache/registry/RegistryEntryData.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/registry/RegistryEntryData.java
#[derive(Debug, Clone)]
pub struct RegistryEntryData<T> {
    /// Numeric ID
    pub id: i32,
    /// Resource key/identifier
    pub key: geyserite_api::util::Identifier,
    /// Entry data
    pub data: T,
}

impl<T> RegistryEntryData<T> {
    /// Create a new registry entry
    pub fn new(id: i32, key: geyserite_api::util::Identifier, data: T) -> Self {
        Self { id, key, data }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dimension_loading() {
        let mut cache = RegistryCache::new();

        let dims = vec![
            ("minecraft:overworld".to_string(), 0, DimensionType {
                has_skylight: true,
                min_y: -64,
                height: 384,
                ..Default::default()
            }),
            ("minecraft:the_nether".to_string(), 1, DimensionType {
                has_skylight: false,
                min_y: 0,
                height: 256,
                ultrawarm: true,
                coordinate_scale: 8.0,
                ..Default::default()
            }),
        ];

        cache.load_dimensions(dims);

        assert_eq!(cache.dimensions().len(), 2);
        assert!(cache.dimension("minecraft:overworld").is_some());
        assert!(cache.dimension_by_id(1).is_some());
        assert!(cache.dimension_by_id(1).unwrap().ultrawarm);
    }

    #[test]
    fn test_biome_loading() {
        let mut cache = RegistryCache::new();

        let biomes = vec![
            ("minecraft:plains".to_string(), 0, BiomeData::default()),
            ("minecraft:desert".to_string(), 1, BiomeData {
                temperature: 2.0,
                downfall: 0.0,
                has_precipitation: false,
                ..Default::default()
            }),
        ];

        cache.load_biomes(biomes);

        assert_eq!(cache.biomes().len(), 2);
        assert!(cache.biome("minecraft:desert").is_some());
        assert_eq!(cache.biome("minecraft:desert").unwrap().temperature, 2.0);
    }

    #[test]
    fn test_dimension_default_clock() {
        let mut cache = RegistryCache::new();

        let dims = vec![
            (
                "minecraft:overworld".to_string(),
                0,
                DimensionType {
                    default_clock: Some("minecraft:overworld".to_string()),
                    ..Default::default()
                },
            ),
            ("minecraft:the_end".to_string(), 1, DimensionType::default()),
        ];
        cache.load_dimensions(dims);

        assert_eq!(
            cache.dimension("minecraft:overworld").unwrap().default_clock,
            Some("minecraft:overworld".to_string())
        );
        // No default_clock declared for this dimension.
        assert_eq!(cache.dimension("minecraft:the_end").unwrap().default_clock, None);
    }

    #[test]
    fn test_variant_registry_id_reverse_lookup() {
        let mut cache = RegistryCache::new();

        cache.load_variant_registry(
            "minecraft:world_clock",
            vec![
                ("minecraft:overworld".to_string(), 0),
                ("minecraft:the_nether".to_string(), 1),
            ],
        );

        assert_eq!(cache.variant_registry_id("minecraft:world_clock", "minecraft:overworld"), Some(0));
        assert_eq!(cache.variant_registry_id("minecraft:world_clock", "minecraft:the_nether"), Some(1));
        // Unknown key
        assert_eq!(cache.variant_registry_id("minecraft:world_clock", "minecraft:the_end"), None);
        // Unknown registry
        assert_eq!(cache.variant_registry_id("minecraft:unknown_registry", "minecraft:overworld"), None);
    }

    #[test]
    fn test_single_variant_registry_id() {
        let mut cache = RegistryCache::new();

        // Zero entries: no fallback possible.
        assert_eq!(cache.single_variant_registry_id("minecraft:world_clock"), None);

        cache.load_variant_registry(
            "minecraft:world_clock",
            vec![("minecraft:overworld".to_string(), 0)],
        );
        assert_eq!(cache.single_variant_registry_id("minecraft:world_clock"), Some(0));

        // A second entry means the registry is ambiguous - no fallback.
        cache.load_variant_registry(
            "minecraft:world_clock",
            vec![
                ("minecraft:overworld".to_string(), 0),
                ("minecraft:the_nether".to_string(), 1),
            ],
        );
        assert_eq!(cache.single_variant_registry_id("minecraft:world_clock"), None);

        // Unknown registry.
        assert_eq!(cache.single_variant_registry_id("minecraft:unknown_registry"), None);
    }

    #[test]
    fn test_variant_registry_loading() {
        let mut cache = RegistryCache::new();

        cache.load_variant_registry(
            "minecraft:cat_variant",
            vec![
                ("minecraft:black".to_string(), 0),
                ("minecraft:red".to_string(), 1),
            ],
        );

        assert_eq!(
            cache.variant_registry_entry("minecraft:cat_variant", 0),
            Some("minecraft:black")
        );
        assert_eq!(
            cache.variant_registry_entry("minecraft:cat_variant", 1),
            Some("minecraft:red")
        );
        // Unknown network ID
        assert_eq!(cache.variant_registry_entry("minecraft:cat_variant", 99), None);
        // Unknown registry
        assert_eq!(cache.variant_registry_entry("minecraft:pig_variant", 0), None);
    }

    #[test]
    fn test_variant_registry_cleared() {
        let mut cache = RegistryCache::new();
        cache.load_variant_registry("minecraft:pig_variant", vec![("minecraft:temperate".to_string(), 0)]);
        assert!(cache.variant_registry_entry("minecraft:pig_variant", 0).is_some());

        cache.clear();
        assert!(cache.variant_registry_entry("minecraft:pig_variant", 0).is_none());
    }

    #[test]
    fn test_resolvable_network_id_trim_material_strips_minecraft_namespace() {
        let mut cache = RegistryCache::new();
        cache.load_trim_materials(vec![(
            "redstone".to_string(),
            7,
            TrimMaterial {
                id: String::new(),
                registry_id: 0,
                color: String::new(),
                trim_item: String::new(),
            },
        )]);

        // trim_materials is keyed by `Key.asMinimalString()` ("redstone"), but resolvable
        // component JSON references carry the full key ("minecraft:redstone") - this must still
        // resolve.
        assert_eq!(
            cache.resolvable_network_id("minecraft:trim_material", "minecraft:redstone"),
            7
        );
    }

    #[test]
    fn test_resolvable_network_id_damage_type() {
        let mut cache = RegistryCache::new();
        cache.load_damage_types(vec![(
            "minecraft:spear".to_string(),
            3,
            DamageType {
                id: String::new(),
                registry_id: 0,
                scaling: String::new(),
                exhaustion: 0.0,
                message_id: String::new(),
                effects: String::new(),
            },
        )]);

        assert_eq!(
            cache.resolvable_network_id("minecraft:damage_type", "minecraft:spear"),
            3
        );
    }

    #[test]
    fn test_resolvable_network_id_variant_registry_fallback() {
        let mut cache = RegistryCache::new();
        cache.load_variant_registry("minecraft:chicken_variant", vec![("minecraft:cold".to_string(), 1)]);

        assert_eq!(
            cache.resolvable_network_id("minecraft:chicken_variant", "minecraft:cold"),
            1
        );
    }

    #[test]
    fn test_resolvable_network_id_unresolvable_returns_negative_one() {
        let cache = RegistryCache::new();
        assert_eq!(
            cache.resolvable_network_id("minecraft:trim_material", "minecraft:unknown"),
            -1
        );
        // A registry this port doesn't back with data-driven entries at all.
        assert_eq!(
            cache.resolvable_network_id("minecraft:banner_pattern", "minecraft:whatever"),
            -1
        );
    }
}
