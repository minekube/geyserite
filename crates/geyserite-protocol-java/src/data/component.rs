//! Data components for Java Edition items
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/data/game/item/component/DataComponentTypes.java
//! Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/data/game/item/component/DataComponentTypes.java
//!
//! Data components represent the various properties that can be attached to items.
//! This includes custom names, damage, enchantments, book contents, and many other
//! item-specific data.

use bytes::{Buf, BufMut, Bytes, BytesMut};
use std::collections::{HashMap, HashSet};

use crate::data::nbt_component::NbtComponentSerializer;
use crate::packet::{write_string, write_varint};

crate::packet::numbered! {
    /// In the order of `DataComponentTypes.register()`. A patch has nothing but the ids in front of
    /// the values, so a wrong order corrupts everything after the first component.
    enum DataComponentType: i32 {
        CustomData, MaxStackSize, MaxDamage, Damage, Unbreakable, UseEffects, CustomName,
        MinimumAttackCharge, DamageType, ItemName, ItemModel, Lore, Rarity, Enchantments,
        CanPlaceOn, CanBreak, AttributeModifiers, CustomModelData, TooltipDisplay, RepairCost,
        CreativeSlotLock, EnchantmentGlintOverride, IntangibleProjectile, Food, Consumable,
        UseRemainder, UseCooldown, DamageResistant, Tool, Weapon, AttackRange, Enchantable,
        Equippable, Repairable, Glider, TooltipStyle, DeathProtection, BlocksAttacks,
        PiercingWeapon, KineticWeapon, AttackAnimation, InteractAnimation, AdditionalTradeCost,
        BlockTransformer, VillagerFood, DispenseBehavior, StoredEnchantments, Dye, DyedColor, MapId,
        MapDecorations, MapPostProcessing, ChargedProjectiles, BundleContents, PotionContents,
        PotionDurationScale, SuspiciousStewEffects, WritableBookContent, WrittenBookContent, Trim,
        DebugStickState, EntityData, BucketEntityData, BlockEntityData, Instrument,
        ProvidesTrimMaterial, OminousBottleAmplifier, JukeboxPlayable, ProvidesBannerPatterns,
        Recipes, LodestoneTracker, FireworkExplosion, Fireworks, Profile, NoteBlockSound,
        BannerPatterns, BaseColor, PotDecorations, Container, BlockState, Bees, SulfurCubeContent,
        Lock, ContainerLoot, BreakSound, Compostable, CookingFuel, BrewingFuel, MobVisibility,
        VillagerVariant, WolfVariant, WolfSoundVariant, WolfCollar, FoxVariant, SalmonSize,
        ParrotVariant, TropicalFishPattern, TropicalFishBaseColor, TropicalFishPatternColor,
        MooshroomVariant, RabbitVariant, PigVariant, PigSoundVariant, CowVariant, CowSoundVariant,
        ChickenVariant, ChickenSoundVariant, ZombieNautilusVariant, FrogVariant, HorseVariant,
        PaintingVariant, LlamaVariant, AxolotlVariant, CatVariant, CatSoundVariant, CatCollar,
        SheepColor, ShulkerColor, ProvidesPotteryPattern, SignTextFront, SignTextBack, Waxed,
        CushionColor,
    }
}

impl DataComponentType {
    /// Get the component type from its key. The namespace may be missing if it's `minecraft`.
    ///
    /// Ported from: `DataComponentTypes.fromKey`
    pub fn from_key(key: &str) -> Option<Self> {
        let key = key.strip_prefix("minecraft:").unwrap_or(key);
        Self::VALUES.iter().copied().find(|component| component.has_key(key))
    }

    /// The keys are the names of the types in snake case, with a slash after the entity
    fn has_key(self, key: &str) -> bool {
        let mut snake_case = String::new();
        for c in format!("{self:?}").chars() {
            if c.is_ascii_uppercase() && !snake_case.is_empty() {
                snake_case.push('_');
            }
            snake_case.push(c.to_ascii_lowercase());
        }
        let has_entity = self == Self::CushionColor
            || (Self::VillagerVariant as i32..=Self::ShulkerColor as i32).contains(&(self as i32));
        snake_case == key.replace('/', "_") && has_entity == key.contains('/')
    }
}

/// A collection of data components attached to an item
#[derive(Debug, Clone, Default)]
pub struct DataComponents {
    components: HashMap<DataComponentType, DataComponentValue>,
    /// Component types explicitly removed by a `DataComponentsPatch`.
    ///
    /// Java represents these as `null` values in the patch map. Keeping them separate from
    /// absent entries is essential: absent means "inherit the item's defaults", while removed
    /// means "do not inherit this default".
    removed: HashSet<DataComponentType>,
    /// The bytes the server sent for a component, as not every part of them is decoded. They
    /// are what it gets back if a player in creative mode moves the item.
    wire: HashMap<DataComponentType, Box<[u8]>>,
}

impl PartialEq for DataComponents {
    fn eq(&self, other: &Self) -> bool {
        self.components == other.components && self.removed == other.removed
    }
}

/// Value that can be stored in a data component
#[derive(Debug, Clone, PartialEq)]
pub enum DataComponentValue {
    /// Custom NBT data
    CustomData(Vec<u8>),
    /// Integer value
    Int(i32),
    /// Registry-ID set used by resolved `HolderSet` default components.
    IntList(Vec<i32>),
    /// Float value
    Float(f32),
    /// Boolean value
    Bool(bool),
    /// String value
    String(String),
    /// Java's `minecraft:custom_model_data` lists used by resource-pack and
    /// custom-item predicates.
    CustomModelData(CustomModelData),
    /// Text component (JSON)
    TextComponent(String),
    /// List of strings
    StringList(Vec<String>),
    /// Controls whether the whole item tooltip, or individual component-derived sections, are
    /// visible to the player.
    TooltipDisplay(TooltipDisplay),
    /// Java's item-stack-template lists, used by `charged_projectiles` and
    /// `bundle_contents`. These must retain the item IDs, counts, and patches: custom item
    /// predicates inspect both projectile kind/count and the exact bundle fullness.
    ItemStackList(Vec<ItemStackTemplate>),
    /// Cooldown duration and optional shared cooldown group.
    UseCooldown(UseCooldown),
    UseEffects(UseEffects),
    Food(FoodProperties),
    Consumable(Consumable),
    Tool(ToolData),
    /// `CanBreak`/`CanPlaceOn` (both use the same `AdventureModePredicate` wire shape).
    AdventureModePredicate(AdventureModePredicate),
    AttackRange(AttackRange),
    KineticWeapon(KineticWeapon),
    SwingAnimation(SwingAnimation),
    Repairable(HolderSet),
    /// Enchantments list
    Enchantments(ItemEnchantments),
    /// Per-stack Java attribute modifiers. These remain distinct from gathered base components:
    /// Geyser only creates modifier lore for this patch value.
    AttributeModifiers(ItemAttributeModifiers),
    /// Writable book content (book and quill)
    WritableBookContent(WritableBookContent),
    /// Written book content (written book)
    WrittenBookContent(WrittenBookContent),
    /// Resolvable profile (player head)
    Profile(ResolvableProfile),
    /// Equippable item data
    Equippable(Equippable),
    /// Armor trim (smithing template result)
    Trim(ArmorTrim),
    /// Potion contents (potion type + optional custom color)
    PotionContents(PotionContents),
    /// `Holder<Instrument>` (goat horn sound-effect data; see [`InstrumentHolder`])
    Instrument(InstrumentHolder),
    /// `Holder<ArmorTrim.TrimMaterial>` (declares which trim material an item, e.g. an ingot,
    /// provides; see [`TrimMaterialHolder`])
    ProvidesTrimMaterial(TrimMaterialHolder),
    /// `Holder<JukeboxSong>` selected by a music disc.
    JukeboxPlayable(JukeboxSongHolder),
    PotDecorations(Box<PotDecorations>),
    /// Unit type (marker component with no data)
    Unit,
    /// The bytes of a component no logic reads yet
    Raw(Vec<u8>),
}

/// Value of Java's `minecraft:custom_model_data` component.
///
/// Ported from: org.geysermc.mcprotocollib.protocol.data.game.item.component.CustomModelData
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CustomModelData {
    pub floats: Vec<f32>,
    pub bools: Vec<bool>,
    pub strings: Vec<String>,
    pub colors: Vec<i32>,
}

/// An always-present Java item stack template embedded in a component value.
///
/// Ported from `MinecraftTypes.readItemStackTemplate` in MCProtocolLib. Unlike optional
/// inventory stacks it has no empty sentinel; it is encoded as item id, count, then patch.
#[derive(Debug, Clone, PartialEq)]
pub struct ItemStackTemplate {
    pub item_id: i32,
    pub count: i32,
    pub data_components: DataComponents,
}

/// Java `TooltipDisplay` item component.
///
/// Ported from: org.geysermc.mcprotocollib.protocol.data/game/item/component/TooltipDisplay.java
/// Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/data/game/item/component/TooltipDisplay.java
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TooltipDisplay {
    pub split_lines: bool,
    pub hide_tooltip: bool,
    pub hidden_components: Vec<DataComponentType>,
}

/// Java `UseCooldown` item component.
#[derive(Debug, Clone, PartialEq)]
pub struct UseCooldown {
    pub seconds: f32,
    pub cooldown_group: Option<String>,
}

/// Default-item component values used by the custom-item-v2 registration path.
#[derive(Debug, Clone, PartialEq)]
pub struct UseEffects { pub can_sprint: bool, pub interact_vibrations: bool, pub speed_multiplier: f32 }
#[derive(Debug, Clone, PartialEq)]
pub struct FoodProperties { pub nutrition: i32, pub saturation: f32, pub can_always_eat: bool }
#[derive(Debug, Clone, PartialEq)]
pub struct Consumable { pub consume_seconds: f32, pub animation: i32 }
/// One entry in `ToolData.rules`.
///
/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/item/component/ToolData.Rule.java
#[derive(Debug, Clone, PartialEq)]
pub struct ToolRule {
    pub blocks: HolderSet,
    pub speed: Option<f32>,
    pub correct_for_drops: Option<bool>,
}

/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/item/component/ToolData.java
#[derive(Debug, Clone, PartialEq)]
pub struct ToolData {
    pub rules: Vec<ToolRule>,
    pub default_mining_speed: f32,
    pub damage_per_block: i32,
    pub can_destroy_blocks_in_creative: bool,
}
#[derive(Debug, Clone, PartialEq)]
pub struct AttackRange { pub min_reach: f32, pub max_reach: f32, pub min_creative_reach: f32, pub max_creative_reach: f32, pub hitbox_margin: f32 }

/// A single block-state property constraint within a [`BlockPredicate`].
///
/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/item/component/AdventureModePredicate.PropertyMatcher.java
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PropertyMatcher {
    pub name: String,
    pub value: Option<String>,
    pub min_value: Option<String>,
    pub max_value: Option<String>,
}

/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/item/component/AdventureModePredicate.BlockPredicate.java
///
/// `nbt`/`components` are read off the wire (so byte alignment stays correct) but not stored:
/// Geyser's own `BlockUtils.blockMatchesPredicate` deliberately does not check them either
/// ("Not checking NBT or data components - assume the predicate matches").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockPredicate {
    pub blocks: Option<HolderSet>,
    pub properties: Option<Vec<PropertyMatcher>>,
}

/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/item/component/AdventureModePredicate.java
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdventureModePredicate {
    pub predicates: Vec<BlockPredicate>,
}
#[derive(Debug, Clone, PartialEq)]
pub struct KineticWeaponCondition { pub max_duration_ticks: i32, pub min_speed: f32, pub min_relative_speed: f32 }
#[derive(Debug, Clone, PartialEq)]
pub struct KineticWeapon { pub delay_ticks: i32, pub dismount_conditions: Option<KineticWeaponCondition> }

crate::packet::numbered! {
    /// Ported from: `SwingAnimation.Type`
    enum SwingAnimationType: i32 { None, Whack, Stab }
}

/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/item/component/SwingAnimation.java
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SwingAnimation {
    pub animation_type: SwingAnimationType,
    pub duration: i32,
}

impl SwingAnimation {
    /// Ported from: `ItemTypes.readSwingAnimation`
    pub(crate) fn read(buf: &mut Bytes) -> Result<Self, ComponentReadError> {
        let animation_type = SwingAnimationType::from_id(read_varint(buf)?);
        Ok(Self {
            animation_type: animation_type.unwrap_or(SwingAnimationType::None),
            duration: read_varint(buf)?,
        })
    }

    /// Ported from: `ItemTypes.writeSwingAnimation`
    pub(crate) fn write(&self, buf: &mut BytesMut) {
        write_varint(buf, self.animation_type as i32);
        write_varint(buf, self.duration);
    }
}

/// The items a pot was made of, by their side
///
/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/item/component/PotDecorations.java
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PotDecorations {
    pub back: Option<ItemStackTemplate>,
    pub left: Option<ItemStackTemplate>,
    pub right: Option<ItemStackTemplate>,
    pub front: Option<ItemStackTemplate>,
}

/// Enchantments on an item
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ItemEnchantments {
    pub enchantments: Vec<Enchantment>,
    pub show_in_tooltip: bool,
}

/// Ported from MCProtocolLib's `ItemAttributeModifiers`.
#[derive(Debug, Clone, PartialEq)]
pub struct ItemAttributeModifiers { pub modifiers: Vec<ItemAttributeModifierEntry> }
#[derive(Debug, Clone, PartialEq)]
pub struct ItemAttributeModifierEntry {
    pub attribute: i32, pub id: String, pub amount: f64,
    pub operation: AttributeModifierOperation, pub slot: EquipmentSlotGroup,
    pub display: AttributeModifierDisplay,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttributeModifierOperation { Add, AddMultipliedBase, AddMultipliedTotal }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EquipmentSlotGroup { Any, MainHand, OffHand, Hand, Feet, Legs, Chest, Head, Armor, Body, Saddle }
#[derive(Debug, Clone, PartialEq)]
pub enum AttributeModifierDisplay { Default, Hidden, Override(String) }

/// A single enchantment
#[derive(Debug, Clone, PartialEq)]
pub struct Enchantment {
    pub id: i32,
    pub level: i32,
}

/// Filterable text (can have raw and filtered versions)
#[derive(Debug, Clone, PartialEq)]
pub struct Filterable<T> {
    pub raw: T,
    pub filtered: Option<T>,
}

impl<T> Filterable<T> {
    pub fn new(raw: T) -> Self {
        Self {
            raw,
            filtered: None,
        }
    }

    pub fn with_filtered(raw: T, filtered: T) -> Self {
        Self {
            raw,
            filtered: Some(filtered),
        }
    }
}

/// Writable book content (book and quill)
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WritableBookContent {
    pub pages: Vec<Filterable<String>>,
}

/// Written book content (published book)
#[derive(Debug, Clone, PartialEq)]
pub struct WrittenBookContent {
    pub title: Filterable<String>,
    pub author: String,
    pub generation: i32,
    pub pages: Vec<Filterable<String>>,
    pub resolved: bool,
}

impl Default for WrittenBookContent {
    fn default() -> Self {
        Self {
            title: Filterable::new(String::new()),
            author: String::new(),
            generation: 0,
            pages: Vec::new(),
            resolved: false,
        }
    }
}

/// Resolvable player profile (for player heads)
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ResolvableProfile {
    pub name: Option<String>,
    pub uuid: Option<uuid::Uuid>,
    pub properties: Vec<ProfileProperty>,
    /// Whether the client has to find out the rest on its own
    pub dynamic: bool,
    pub skin: ProfileSkin,
}

/// Textures from the resource pack that replace those of a profile
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProfileSkin {
    pub body: Option<String>,
    pub cape: Option<String>,
    pub elytra: Option<String>,
    pub slim: Option<bool>,
}

/// Equipment slot for equippable items
///
/// Network IDs are NOT sequential - they match the Java protocol wire format.
///
/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/entity/EquipmentSlot.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EquipmentSlot {
    MainHand,
    OffHand,
    Boots,
    Leggings,
    Chestplate,
    Helmet,
    Body,
    Saddle,
}

impl EquipmentSlot {
    /// Network ID used in protocol serialization (NOT sequential)
    pub fn network_id(self) -> i32 {
        match self {
            Self::MainHand => 0,
            Self::OffHand => 5,
            Self::Boots => 1,
            Self::Leggings => 2,
            Self::Chestplate => 3,
            Self::Helmet => 4,
            Self::Body => 6,
            Self::Saddle => 7,
        }
    }

    /// Look up slot by network ID
    pub fn from_network_id(id: i32) -> Self {
        match id {
            0 => Self::MainHand,
            1 => Self::Boots,
            2 => Self::Leggings,
            3 => Self::Chestplate,
            4 => Self::Helmet,
            5 => Self::OffHand,
            6 => Self::Body,
            7 => Self::Saddle,
            _ => Self::MainHand, // fallback
        }
    }

    /// Enum ordinal (for non-network uses)
    pub fn ordinal(self) -> i32 {
        match self {
            Self::MainHand => 0,
            Self::OffHand => 1,
            Self::Boots => 2,
            Self::Leggings => 3,
            Self::Chestplate => 4,
            Self::Helmet => 5,
            Self::Body => 6,
            Self::Saddle => 7,
        }
    }
}

/// Equippable component data
///
/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/item/component/Equippable.java
#[derive(Debug, Clone, PartialEq)]
pub struct Equippable {
    pub slot: EquipmentSlot,
    pub allowed_entities: Option<HolderSet>,
    pub dispensable: bool,
    pub swappable: bool,
    pub damage_on_hurt: bool,
    pub equip_on_interact: bool,
    pub can_be_sheared: bool,
}

/// A registry holder set encoded either as a tag or as explicit numeric IDs.
///
/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/item/component/HolderSet.java
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HolderSet {
    Tag(String),
    Direct(Vec<i32>),
}

impl HolderSet {
    /// Ported from: `MinecraftTypes.readHolderSet`
    pub(crate) fn read(buf: &mut Bytes) -> crate::error::Result<Self> {
        use crate::packet::{read_string, read_varint};

        let size = read_varint(buf)?;
        if size == 0 {
            return Ok(Self::Tag(read_string(buf)?));
        }
        // Every id has at least one byte
        let count = usize::try_from(size - 1).ok().filter(|count| *count <= buf.len());
        let count = count.ok_or_else(|| {
            crate::error::JavaProtocolError::Decoding(format!("Holder set of the size {size}"))
        })?;
        Ok(Self::Direct((0..count).map(|_| read_varint(buf)).collect::<crate::error::Result<_>>()?))
    }

    /// Ported from: `MinecraftTypes.writeHolderSet`
    pub(crate) fn write(&self, buf: &mut BytesMut) {
        match self {
            Self::Tag(tag) => {
                write_varint(buf, 0);
                write_string(buf, tag);
            }
            Self::Direct(ids) => {
                write_varint(buf, ids.len() as i32 + 1);
                for id in ids {
                    write_varint(buf, *id);
                }
            }
        }
    }
}

/// A property in a player profile (like textures)
#[derive(Debug, Clone, PartialEq)]
pub struct ProfileProperty {
    pub name: String,
    pub value: String,
    pub signature: Option<String>,
}

/// Potion contents component
///
/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/item/component/PotionContents.java
#[derive(Debug, Clone, PartialEq)]
pub struct PotionContents {
    /// The potion type ID (ordinal from the Potion registry)
    pub potion_id: i32,
    /// Custom color override (-1 means no custom color)
    pub custom_color: i32,
}

impl PotionContents {
    /// Create a new potion contents with just the potion ID
    pub fn new(potion_id: i32) -> Self {
        Self {
            potion_id,
            custom_color: -1,
        }
    }

    /// Get the potion ID
    pub fn potion_id(&self) -> i32 {
        self.potion_id
    }
}

/// Armor trim (smithing template result) applied to an item.
///
/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/item/component/ArmorTrim.java
#[derive(Debug, Clone, PartialEq)]
pub struct ArmorTrim {
    pub material: TrimMaterialHolder,
    pub pattern: crate::packets::clientbound::TrimPatternHolder,
}

/// A `Holder<ArmorTrim.TrimMaterial>` - either a reference to a server-sent
/// `minecraft:trim_material` registry entry (by network ID), or inline custom material data
/// that doesn't exist in any registry.
///
/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/Holder.java
/// (`Holder.ofId`/`Holder.ofCustom`), as read for `ArmorTrim.material()`.
#[derive(Debug, Clone, PartialEq)]
pub enum TrimMaterialHolder {
    /// `Holder.isId() == true`. The registry (network) ID (already adjusted for the wire's
    /// `0 = custom, N = id (N - 1)` convention - see [`read_trim_material_holder`]).
    RegistryId(i32),
    /// `Holder.isCustom() == true`. Inline material data.
    Custom(TrimMaterial),
}

/// Ported from: `ArmorTrim.TrimMaterial` nested record in
/// org/geysermc/mcprotocollib/protocol/data/game/item/component/ArmorTrim.java
#[derive(Debug, Clone, PartialEq)]
pub struct TrimMaterial {
    /// The color palette that the texture of the trim gets
    pub palette_id: String,
    /// Raw NBT-encoded `description` text component (unparsed - kept only so parsing stays
    /// byte-accurate; nothing that currently consumes `TrimMaterial` needs the description,
    /// matching the existing precedent in `packets::clientbound::TrimPattern::description`).
    pub description: Vec<u8>,
}

/// A `Holder<Instrument>` - either a reference to a server-sent `minecraft:instrument`
/// registry entry (by network ID), or inline custom instrument data.
///
/// New in protocol 775 (26.1): replaces the old `InstrumentComponent` wrapper record (which
/// held an optional `Holder<Instrument>` *or* a plain `Key` fallback, gated by a leading
/// boolean) - the `DataComponentTypes.INSTRUMENT` component itself is now directly a
/// `Holder<Instrument>`, with no boolean/location-fallback wrapper.
///
/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/Holder.java, as read for
/// `DataComponentTypes.INSTRUMENT`.
#[derive(Debug, Clone, PartialEq)]
pub enum InstrumentHolder {
    /// The registry (network) ID (already adjusted for the wire's `0 = custom, N = id (N - 1)`
    /// convention).
    RegistryId(i32),
    /// Inline instrument data.
    Custom(Instrument),
}

/// Ported from: `Instrument` record in
/// org/geysermc/mcprotocollib/protocol/data/game/item/component/Instrument.java
#[derive(Debug, Clone, PartialEq)]
pub struct Instrument {
    pub sound_event: crate::data::Sound,
    pub use_duration: f32,
    pub range: f32,
    pub durability_damage: i32,
    /// `description` text component, converted to JSON (see [`crate::data::nbt_component`]).
    pub description: String,
}

/// A `Holder<JukeboxSong>` - either a reference to a server-sent `minecraft:jukebox_song`
/// registry entry (by network ID), or inline custom song data.
///
/// New in protocol 775 (26.1): replaces the old `JukeboxPlayable` wrapper record (which held an
/// optional `Holder<JukeboxSong>` *or* a plain `Key` fallback, gated by a leading boolean) - the
/// `DataComponentTypes.JUKEBOX_PLAYABLE` component itself is now directly a `Holder<JukeboxSong>`.
///
/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/Holder.java, as read for
/// `DataComponentTypes.JUKEBOX_PLAYABLE`.
#[derive(Debug, Clone, PartialEq)]
pub enum JukeboxSongHolder {
    /// The registry (network) ID (already adjusted for the wire's `0 = custom, N = id (N - 1)`
    /// convention).
    RegistryId(i32),
    /// Inline song data.
    Custom(JukeboxSong),
}

/// Ported from: `JukeboxSong` record in
/// org/geysermc/mcprotocollib/protocol/data/game/item/component/JukeboxSong.java
#[derive(Debug, Clone, PartialEq)]
pub struct JukeboxSong {
    pub sound_event: crate::data::Sound,
    /// `description` text component, converted to JSON (see [`crate::data::nbt_component`]).
    pub description: String,
    pub length_in_seconds: f32,
    pub comparator_output: i32,
}

impl DataComponents {
    /// Create an empty components collection
    pub fn new() -> Self {
        Self::default()
    }

    /// Get a component value
    pub fn get(&self, component_type: DataComponentType) -> Option<&DataComponentValue> {
        self.components.get(&component_type)
    }

    /// Set a component value
    pub fn put(&mut self, component_type: DataComponentType, value: DataComponentValue) {
        self.removed.remove(&component_type);
        self.wire.remove(&component_type);
        self.components.insert(component_type, value);
    }

    /// Remove a component
    pub fn remove(&mut self, component_type: DataComponentType) -> Option<DataComponentValue> {
        self.wire.remove(&component_type);
        self.components.remove(&component_type)
    }

    /// Explicitly remove a component inherited from the item's base components.
    pub fn mark_removed(&mut self, component_type: DataComponentType) {
        self.remove(component_type);
        self.removed.insert(component_type);
    }

    /// Whether this patch explicitly removes `component_type`.
    pub fn is_removed(&self, component_type: DataComponentType) -> bool {
        self.removed.contains(&component_type)
    }

    /// Applies this Java `DataComponentsPatch` over `base`.
    ///
    /// This is Java `DataComponents.putAll`: additions and replacements win first, then each
    /// explicit null entry removes the corresponding inherited component.
    pub fn apply_patch_to(&self, base: &mut DataComponents) {
        for (&component_type, value) in &self.components {
            base.put(component_type, value.clone());
        }
        for &component_type in &self.removed {
            base.remove(component_type);
        }
    }

    /// Check if a component exists
    pub fn contains(&self, component_type: DataComponentType) -> bool {
        self.components.contains_key(&component_type)
    }

    /// Component kinds present in this patch. Used by custom-item predicate contexts without
    /// exposing the backing map for mutation.
    pub fn component_types(&self) -> impl Iterator<Item = DataComponentType> + '_ {
        self.components.keys().copied()
    }

    /// Get as integer if the component is an Int type
    pub fn get_int(&self, component_type: DataComponentType) -> Option<i32> {
        match self.get(component_type)? {
            DataComponentValue::Int(v) => Some(*v),
            _ => None,
        }
    }

    /// Get as string if the component is a String type
    pub fn get_string(&self, component_type: DataComponentType) -> Option<&str> {
        match self.get(component_type)? {
            DataComponentValue::String(v) => Some(v),
            _ => None,
        }
    }

    /// Gets the full custom-model-data predicate payload, if present.
    pub fn get_custom_model_data(&self) -> Option<&CustomModelData> {
        match self.get(DataComponentType::CustomModelData)? {
            DataComponentValue::CustomModelData(value) => Some(value),
            _ => None,
        }
    }

    /// Gets a decoded component-owned item stack list.
    pub fn get_item_stack_list(&self, component_type: DataComponentType) -> Option<&[ItemStackTemplate]> {
        match self.get(component_type)? {
            DataComponentValue::ItemStackList(stacks) => Some(stacks),
            _ => None,
        }
    }

    /// Get as text component if present
    pub fn get_text_component(&self, component_type: DataComponentType) -> Option<&str> {
        match self.get(component_type)? {
            DataComponentValue::TextComponent(v) => Some(v),
            _ => None,
        }
    }

    /// Get tooltip visibility settings if present.
    pub fn get_tooltip_display(&self) -> Option<&TooltipDisplay> {
        match self.get(DataComponentType::TooltipDisplay)? {
            DataComponentValue::TooltipDisplay(display) => Some(display),
            _ => None,
        }
    }

    /// Get writable book content
    pub fn get_writable_book(&self) -> Option<&WritableBookContent> {
        match self.get(DataComponentType::WritableBookContent)? {
            DataComponentValue::WritableBookContent(c) => Some(c),
            _ => None,
        }
    }

    /// Get written book content
    pub fn get_written_book(&self) -> Option<&WrittenBookContent> {
        match self.get(DataComponentType::WrittenBookContent)? {
            DataComponentValue::WrittenBookContent(c) => Some(c),
            _ => None,
        }
    }

    /// Get enchantments
    pub fn get_enchantments(&self) -> Option<&ItemEnchantments> {
        match self.get(DataComponentType::Enchantments)? {
            DataComponentValue::Enchantments(e) => Some(e),
            _ => None,
        }
    }

    pub fn get_attribute_modifiers(&self) -> Option<&ItemAttributeModifiers> {
        match self.get(DataComponentType::AttributeModifiers)? {
            DataComponentValue::AttributeModifiers(modifiers) => Some(modifiers),
            _ => None,
        }
    }

    /// Get profile for player heads
    pub fn get_profile(&self) -> Option<&ResolvableProfile> {
        match self.get(DataComponentType::Profile)? {
            DataComponentValue::Profile(p) => Some(p),
            _ => None,
        }
    }

    /// Get equippable component
    pub fn get_equippable(&self) -> Option<&Equippable> {
        match self.get(DataComponentType::Equippable)? {
            DataComponentValue::Equippable(e) => Some(e),
            _ => None,
        }
    }

    /// Set equippable component
    pub fn set_equippable(&mut self, equippable: Equippable) {
        self.put(
            DataComponentType::Equippable,
            DataComponentValue::Equippable(equippable),
        );
    }

    /// Get armor trim component
    pub fn get_trim(&self) -> Option<&ArmorTrim> {
        match self.get(DataComponentType::Trim)? {
            DataComponentValue::Trim(t) => Some(t),
            _ => None,
        }
    }

    /// Get potion contents component
    pub fn get_potion_contents(&self) -> Option<&PotionContents> {
        match self.get(DataComponentType::PotionContents)? {
            DataComponentValue::PotionContents(p) => Some(p),
            _ => None,
        }
    }

    /// Set armor trim component
    pub fn set_trim(&mut self, trim: ArmorTrim) {
        self.put(DataComponentType::Trim, DataComponentValue::Trim(trim));
    }

    /// Get the `Holder<Instrument>` component (goat horns)
    pub fn get_instrument(&self) -> Option<&InstrumentHolder> {
        match self.get(DataComponentType::Instrument)? {
            DataComponentValue::Instrument(i) => Some(i),
            _ => None,
        }
    }

    /// Set the `Holder<Instrument>` component
    pub fn set_instrument(&mut self, instrument: InstrumentHolder) {
        self.put(
            DataComponentType::Instrument,
            DataComponentValue::Instrument(instrument),
        );
    }

    /// Get the `Holder<ArmorTrim.TrimMaterial>` component (`PROVIDES_TRIM_MATERIAL`)
    pub fn get_provides_trim_material(&self) -> Option<&TrimMaterialHolder> {
        match self.get(DataComponentType::ProvidesTrimMaterial)? {
            DataComponentValue::ProvidesTrimMaterial(m) => Some(m),
            _ => None,
        }
    }

    /// Set the `Holder<ArmorTrim.TrimMaterial>` component
    pub fn set_provides_trim_material(&mut self, material: TrimMaterialHolder) {
        self.put(
            DataComponentType::ProvidesTrimMaterial,
            DataComponentValue::ProvidesTrimMaterial(material),
        );
    }

    /// Get the `Holder<JukeboxSong>` component.
    pub fn get_jukebox_playable(&self) -> Option<&JukeboxSongHolder> {
        match self.get(DataComponentType::JukeboxPlayable)? {
            DataComponentValue::JukeboxPlayable(song) => Some(song),
            _ => None,
        }
    }

    /// Set the `Holder<JukeboxSong>` component.
    pub fn set_jukebox_playable(&mut self, song: JukeboxSongHolder) {
        self.put(
            DataComponentType::JukeboxPlayable,
            DataComponentValue::JukeboxPlayable(song),
        );
    }

    /// Set potion contents component
    pub fn set_potion_contents(&mut self, potion_contents: PotionContents) {
        self.put(
            DataComponentType::PotionContents,
            DataComponentValue::PotionContents(potion_contents),
        );
    }

    /// Set custom name
    pub fn set_custom_name(&mut self, name: String) {
        self.put(
            DataComponentType::CustomName,
            DataComponentValue::TextComponent(name),
        );
    }

    /// Set damage
    pub fn set_damage(&mut self, damage: i32) {
        self.put(DataComponentType::Damage, DataComponentValue::Int(damage));
    }

    /// Set enchantments
    pub fn set_enchantments(&mut self, enchantments: ItemEnchantments) {
        self.put(
            DataComponentType::Enchantments,
            DataComponentValue::Enchantments(enchantments),
        );
    }

    /// Set writable book content
    pub fn set_writable_book(&mut self, content: WritableBookContent) {
        self.put(
            DataComponentType::WritableBookContent,
            DataComponentValue::WritableBookContent(content),
        );
    }

    /// Set written book content
    pub fn set_written_book(&mut self, content: WrittenBookContent) {
        self.put(
            DataComponentType::WrittenBookContent,
            DataComponentValue::WrittenBookContent(content),
        );
    }

    /// Set player profile
    pub fn set_profile(&mut self, profile: ResolvableProfile) {
        self.put(
            DataComponentType::Profile,
            DataComponentValue::Profile(profile),
        );
    }

    /// Get number of components
    pub fn len(&self) -> usize {
        self.components.len()
    }

    /// Check if empty
    pub fn is_empty(&self) -> bool {
        self.components.is_empty() && self.removed.is_empty()
    }
}

// ============================================================================
// Component Reading Functions
// ============================================================================

/// Error type for component reading
#[derive(Debug)]
pub enum ComponentReadError {
    /// Buffer too short
    BufferTooShort,
    /// Unknown component type
    UnknownComponentType(i32),
    /// Invalid component data
    InvalidData(String),
}

impl std::fmt::Display for ComponentReadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::BufferTooShort => write!(f, "Buffer too short"),
            Self::UnknownComponentType(id) => write!(f, "Unknown component type: {id}"),
            Self::InvalidData(msg) => write!(f, "Invalid component data: {msg}"),
        }
    }
}

impl std::error::Error for ComponentReadError {}

impl From<bytes::TryGetError> for ComponentReadError {
    fn from(_: bytes::TryGetError) -> Self {
        Self::BufferTooShort
    }
}

impl From<ComponentReadError> for crate::error::JavaProtocolError {
    fn from(error: ComponentReadError) -> Self {
        Self::Decoding(error.to_string())
    }
}

impl From<crate::error::JavaProtocolError> for ComponentReadError {
    fn from(error: crate::error::JavaProtocolError) -> Self {
        Self::InvalidData(error.to_string())
    }
}

/// Read a VarInt from the buffer
fn read_varint(buf: &mut Bytes) -> Result<i32, ComponentReadError> {
    let mut value: i32 = 0;
    let mut position: u32 = 0;

    loop {
        if !buf.has_remaining() {
            return Err(ComponentReadError::BufferTooShort);
        }
        let byte = buf.try_get_u8()?;
        value |= ((byte & 0x7F) as i32) << position;

        if byte & 0x80 == 0 {
            break;
        }

        position += 7;
        if position >= 32 {
            return Err(ComponentReadError::InvalidData(
                "VarInt too large".to_string(),
            ));
        }
    }

    Ok(value)
}

/// Read the length of a list, whose elements have at least one byte each
fn read_count(buf: &mut Bytes) -> Result<usize, ComponentReadError> {
    let count = usize::try_from(read_varint(buf)?)
        .map_err(|_| ComponentReadError::InvalidData("Negative length".to_string()))?;
    if buf.remaining() < count {
        return Err(ComponentReadError::BufferTooShort);
    }
    Ok(count)
}

fn read_list<T>(
    buf: &mut Bytes,
    read: impl FnMut(&mut Bytes) -> Result<T, ComponentReadError>,
) -> Result<Vec<T>, ComponentReadError> {
    read_list_max(buf, usize::MAX, read)
}

/// Read a list that Java limits to `max` elements
fn read_list_max<T>(
    buf: &mut Bytes,
    max: usize,
    mut read: impl FnMut(&mut Bytes) -> Result<T, ComponentReadError>,
) -> Result<Vec<T>, ComponentReadError> {
    let count = read_count(buf)?;
    if count > max {
        return Err(ComponentReadError::InvalidData(format!("List of {count}, but the limit is {max}")));
    }
    (0..count).map(|_| read(buf)).collect()
}

/// Read the length of an array or list in NBT
fn read_nbt_length(buf: &mut Bytes, element_size: usize) -> Result<usize, ComponentReadError> {
    let length = usize::try_from(buf.try_get_i32()?)
        .map_err(|_| ComponentReadError::InvalidData("Negative NBT length".to_string()))?;
    if buf.remaining() / element_size < length {
        return Err(ComponentReadError::BufferTooShort);
    }
    Ok(length)
}

/// Read a string from the buffer
fn read_string(buf: &mut Bytes) -> Result<String, ComponentReadError> {
    let length = read_count(buf)?;
    let bytes = buf.copy_to_bytes(length);
    String::from_utf8(bytes.to_vec())
        .map_err(|e| ComponentReadError::InvalidData(format!("Invalid UTF-8: {e}")))
}

/// Java refuses NBT with more bytes
const MAX_NBT_SIZE: usize = 2 * 1024 * 1024;

/// Reads a tag with its type in front
///
/// Ported from: `MinecraftTypes.readAnyTag`
fn with_nbt_limit<T>(
    buf: &mut Bytes,
    read: impl FnOnce(&mut Bytes) -> Result<T, ComponentReadError>,
) -> Result<T, ComponentReadError> {
    if buf.len() <= MAX_NBT_SIZE {
        return read(buf);
    }
    // The type is not counted
    let mut limited = buf.slice(..=MAX_NBT_SIZE);
    let length = limited.len();
    let value = read(&mut limited)?;
    buf.advance(length - limited.len());
    Ok(value)
}

/// Skip NBT data in the buffer (reads tag type byte and skips payload)
pub fn skip_nbt(buf: &mut Bytes) -> Result<(), ComponentReadError> {
    with_nbt_limit(buf, |buf| {
        let tag_type = buf.try_get_u8()?;
        skip_nbt_payload(buf, tag_type)
    })
}

const NBT_LIST: u8 = 9;
const NBT_COMPOUND: u8 = 10;

/// Skip a tag that must have this type
///
/// Ported from: `MinecraftTypes.readTagOrThrow`
pub(crate) fn skip_tag(buf: &mut Bytes, tag_type: u8) -> Result<(), ComponentReadError> {
    match buf.first() {
        Some(actual) if *actual != tag_type => Err(ComponentReadError::InvalidData(format!(
            "Expected a tag of type {tag_type}, but got {actual}"
        ))),
        _ => skip_nbt(buf),
    }
}

/// Java refuses deeper NBT too
const MAX_NBT_DEPTH: usize = 512;

fn check_nbt_depth(depth: usize) -> Result<(), ComponentReadError> {
    if depth > MAX_NBT_DEPTH {
        return Err(ComponentReadError::InvalidData("NBT is nested too deeply".to_string()));
    }
    Ok(())
}

/// Skip NBT payload based on tag type (does not read the tag type byte itself)
pub fn skip_nbt_payload(buf: &mut Bytes, tag_type: u8) -> Result<(), ComponentReadError> {
    skip_nbt_payload_at(buf, tag_type, 0)
}

fn skip_nbt_payload_at(buf: &mut Bytes, tag_type: u8, depth: usize) -> Result<(), ComponentReadError> {
    check_nbt_depth(depth)?;
    match tag_type {
        9 => {
            // TAG_List
            let (element_type, length) = read_nbt_list_header(buf)?;
            for _ in 0..length {
                skip_nbt_payload_at(buf, element_type, depth + 1)?;
            }
            Ok(())
        }
        10 => {
            // TAG_Compound
            loop {
                let child_type = buf.try_get_u8()?;
                if child_type == 0 {
                    return Ok(());
                }
                skip_nbt_value(buf, 8)?; // name
                skip_nbt_payload_at(buf, child_type, depth + 1)?;
            }
        }
        _ => skip_nbt_value(buf, tag_type),
    }
}

/// Skips a tag that has no other tags in it
fn skip_nbt_value(buf: &mut Bytes, tag_type: u8) -> Result<(), ComponentReadError> {
    let size = match tag_type {
        0 => 0,
        1 => 1,
        2 => 2,
        3 | 5 => 4,
        4 | 6 => 8,
        7 => read_nbt_length(buf, 1)?,
        8 => buf.try_get_u16()?.into(),
        11 => read_nbt_length(buf, 4)? * 4,
        12 => read_nbt_length(buf, 8)? * 8,
        _ => return Err(unknown_nbt_type(tag_type)),
    };
    if buf.remaining() < size {
        return Err(ComponentReadError::BufferTooShort);
    }
    buf.advance(size);
    Ok(())
}

/// Reads the type of the elements of a list, and how many there are
fn read_nbt_list_header(buf: &mut Bytes) -> Result<(u8, usize), ComponentReadError> {
    let element_type = buf.try_get_u8()?;
    let length = read_nbt_length(buf, 1)?;
    if element_type == 0 && length > 0 {
        return Err(ComponentReadError::InvalidData("NBT list without a type".to_string()));
    }
    Ok((element_type, length))
}

fn unknown_nbt_type(tag_type: u8) -> ComponentReadError {
    ComponentReadError::InvalidData(format!("Unknown NBT tag type: {tag_type}"))
}

/// Read NBT data from the buffer, parsed into an [`nbtx::Value`] tree.
///
/// Mirrors `skip_nbt`/`skip_nbt_payload` exactly (same tag-type byte, same
/// unnamed/network NBT layout used for 1.20.2+ text components), but keeps
/// the decoded value instead of discarding the bytes. Used where the NBT
/// content is actually needed (e.g. advancement titles/descriptions), as
/// opposed to `skip_nbt` which is for NBT the caller doesn't need to read.
pub fn read_nbt(buf: &mut Bytes) -> Result<nbtx::Value, ComponentReadError> {
    with_nbt_limit(buf, |buf| {
        let tag_type = buf.try_get_u8()?;
        read_nbt_payload(buf, tag_type, 0)
    })
}

/// Write what [`read_nbt`] reads.
///
/// Ported from: `MinecraftTypes.writeAnyTag`
pub fn write_nbt(buf: &mut BytesMut, value: &nbtx::Value) {
    buf.put_u8(nbt_type(value));
    write_nbt_payload(buf, value);
}

fn nbt_type(value: &nbtx::Value) -> u8 {
    match value {
        nbtx::Value::Byte(_) => 1,
        nbtx::Value::Short(_) => 2,
        nbtx::Value::Int(_) => 3,
        nbtx::Value::Long(_) => 4,
        nbtx::Value::Float(_) => 5,
        nbtx::Value::Double(_) => 6,
        nbtx::Value::ByteArray(_) => 7,
        nbtx::Value::String(_) => 8,
        nbtx::Value::List(_) => 9,
        nbtx::Value::Compound(_) => 10,
        nbtx::Value::IntArray(_) => 11,
        nbtx::Value::LongArray(_) => 12,
    }
}

fn write_nbt_payload(buf: &mut BytesMut, value: &nbtx::Value) {
    let write_string = |buf: &mut BytesMut, string: &str| {
        let bytes = to_modified_utf8(string);
        buf.put_u16(bytes.len() as u16);
        buf.put_slice(&bytes);
    };
    match value {
        nbtx::Value::Byte(value) => buf.put_i8(*value),
        nbtx::Value::Short(value) => buf.put_i16(*value),
        nbtx::Value::Int(value) => buf.put_i32(*value),
        nbtx::Value::Long(value) => buf.put_i64(*value),
        nbtx::Value::Float(value) => buf.put_f32(*value),
        nbtx::Value::Double(value) => buf.put_f64(*value),
        nbtx::Value::ByteArray(array) => {
            buf.put_i32(array.len() as i32);
            array.iter().for_each(|value| buf.put_u8(*value as u8));
        }
        nbtx::Value::String(string) => write_string(buf, string),
        nbtx::Value::List(list) => {
            buf.put_u8(list.first().map_or(0, nbt_type));
            buf.put_i32(list.len() as i32);
            list.iter().for_each(|value| write_nbt_payload(buf, value));
        }
        nbtx::Value::Compound(map) => {
            for (name, value) in map {
                buf.put_u8(nbt_type(value));
                write_string(buf, name);
                write_nbt_payload(buf, value);
            }
            buf.put_u8(0);
        }
        nbtx::Value::IntArray(array) => {
            buf.put_i32(array.len() as i32);
            array.iter().for_each(|value| buf.put_i32(*value));
        }
        nbtx::Value::LongArray(array) => {
            buf.put_i32(array.len() as i32);
            array.iter().for_each(|value| buf.put_i64(*value));
        }
    }
}

/// Reads a string of NBT, whose length was already checked to exist
///
/// Ported from: `DataInput.readUTF`
fn read_nbt_string(buf: &mut Bytes) -> Result<String, ComponentReadError> {
    let length = buf.try_get_u16()? as usize;
    if buf.remaining() < length {
        return Err(ComponentReadError::BufferTooShort);
    }
    from_modified_utf8(&buf.copy_to_bytes(length))
        .ok_or_else(|| ComponentReadError::InvalidData("Invalid modified UTF-8".to_string()))
}

/// Java writes the UTF-16 code units of a string one by one, so that characters like emojis are two
/// surrogates with three bytes each, and zero has two bytes.
fn from_modified_utf8(bytes: &[u8]) -> Option<String> {
    let mut units = Vec::with_capacity(bytes.len());
    let mut bytes = bytes.iter().map(|byte| u16::from(*byte));
    let continuation = |byte: Option<u16>| byte.filter(|byte| byte & 0xC0 == 0x80).map(|byte| byte & 0x3F);
    while let Some(byte) = bytes.next() {
        units.push(match byte {
            0x00..=0x7F => byte,
            0xC0..=0xDF => (byte & 0x1F) << 6 | continuation(bytes.next())?,
            0xE0..=0xEF => {
                (byte & 0x0F) << 12 | continuation(bytes.next())? << 6 | continuation(bytes.next())?
            }
            _ => return None,
        });
    }
    Some(String::from_utf16_lossy(&units))
}

/// Writes what [`from_modified_utf8`] reads
fn to_modified_utf8(string: &str) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(string.len());
    for unit in string.encode_utf16() {
        let continuation = |shift: u16| (unit >> shift & 0x3F) as u8 | 0x80;
        match unit {
            0x01..=0x7F => bytes.push(unit as u8),
            0x00 | 0x80..=0x7FF => bytes.extend([(unit >> 6) as u8 | 0xC0, continuation(0)]),
            _ => bytes.extend([(unit >> 12) as u8 | 0xE0, continuation(6), continuation(0)]),
        }
    }
    bytes
}

/// Read an NBT payload based on tag type (does not read the tag type byte itself)
fn read_nbt_payload(
    buf: &mut Bytes,
    tag_type: u8,
    depth: usize,
) -> Result<nbtx::Value, ComponentReadError> {
    check_nbt_depth(depth)?;
    match tag_type {
        9 => read_nbt_list(buf, depth),
        10 => read_nbt_compound(buf, depth),
        _ => read_nbt_value(buf, tag_type),
    }
}

fn read_nbt_list(buf: &mut Bytes, depth: usize) -> Result<nbtx::Value, ComponentReadError> {
    let (element_type, length) = read_nbt_list_header(buf)?;
    let mut items = Vec::with_capacity(length.min(1024));
    for _ in 0..length {
        items.push(read_nbt_payload(buf, element_type, depth + 1)?);
    }
    Ok(nbtx::Value::List(items))
}

fn read_nbt_compound(buf: &mut Bytes, depth: usize) -> Result<nbtx::Value, ComponentReadError> {
    let mut map = HashMap::new();
    loop {
        let child_type = buf.try_get_u8()?;
        if child_type == 0 {
            return Ok(nbtx::Value::Compound(map));
        }
        let name = read_nbt_string(buf)?;
        map.insert(name, read_nbt_payload(buf, child_type, depth + 1)?);
    }
}

/// Reads a tag that has no other tags in it
fn read_nbt_value(buf: &mut Bytes, tag_type: u8) -> Result<nbtx::Value, ComponentReadError> {
    Ok(match tag_type {
        // No tag at all, which Java reads as null
        0 => nbtx::Value::Compound(HashMap::new()),
        1 => nbtx::Value::Byte(buf.try_get_i8()?),
        2 => nbtx::Value::Short(buf.try_get_i16()?),
        3 => nbtx::Value::Int(buf.try_get_i32()?),
        4 => nbtx::Value::Long(buf.try_get_i64()?),
        5 => nbtx::Value::Float(buf.try_get_f32()?),
        6 => nbtx::Value::Double(buf.try_get_f64()?),
        7 => {
            let length = read_nbt_length(buf, 1)?;
            nbtx::Value::ByteArray(buf.copy_to_bytes(length).to_vec())
        }
        8 => nbtx::Value::String(read_nbt_string(buf)?),
        11 => {
            let length = read_nbt_length(buf, 4)?;
            nbtx::Value::IntArray((0..length).map(|_| buf.get_i32()).collect())
        }
        12 => {
            let length = read_nbt_length(buf, 8)?;
            nbtx::Value::LongArray((0..length).map(|_| buf.get_i64()).collect())
        }
        _ => return Err(unknown_nbt_type(tag_type)),
    })
}

/// Skip a text component
pub(crate) fn skip_text_component(buf: &mut Bytes) -> Result<(), ComponentReadError> {
    read_text_component(buf)?;
    Ok(())
}

/// Java refuses to read no tag at all in most places
///
/// Ported from: `MinecraftTypes.readAnyTagOrThrow`
fn check_tag(buf: &Bytes) -> Result<(), ComponentReadError> {
    if buf.first() == Some(&0) {
        return Err(ComponentReadError::InvalidData("Expected a tag, but got an end tag".to_string()));
    }
    Ok(())
}

/// Reads a text component as its JSON text
///
/// Ported from: `MinecraftTypes.readComponent`
pub fn read_text_component(buf: &mut Bytes) -> Result<String, ComponentReadError> {
    check_tag(buf)?;
    Ok(NbtComponentSerializer::tag_component_to_json(&read_nbt(buf)?)?)
}

/// Read a holder set, preserving either its tag key or its explicit registry IDs.
fn read_holder_set(buf: &mut Bytes) -> Result<HolderSet, ComponentReadError> {
    Ok(HolderSet::read(buf)?)
}

/// Read one `AdventureModePredicate.BlockPredicate` entry.
///
/// Ported from: `ItemTypes.readBlockPredicate`. `nbt`/`components` are walked byte-for-byte
/// (via [`skip_nbt`]/[`skip_data_component_matchers`]) but not retained - see
/// [`BlockPredicate`]'s doc comment.
fn read_block_predicate(buf: &mut Bytes) -> Result<BlockPredicate, ComponentReadError> {
    let blocks = read_nullable(buf, read_holder_set)?;
    let properties = read_nullable(buf, |buf| {
        read_list(buf, |buf| {
            let name = read_string(buf)?;
            Ok(if read_bool(buf)? {
                PropertyMatcher { name, value: Some(read_string(buf)?), min_value: None, max_value: None }
            } else {
                let (min_value, max_value) = (Some(read_string(buf)?), Some(read_string(buf)?));
                PropertyMatcher { name, value: None, min_value, max_value }
            })
        })
    })?;
    read_nullable(buf, |buf| skip_tag(buf, NBT_COMPOUND))?;
    skip_data_component_matchers(buf)?;
    Ok(BlockPredicate { blocks, properties })
}

/// Reads the fields Geyser uses of an `Equippable` and skips the others.
///
/// Ported from: `ItemTypes.readEquippable`
fn read_equippable(buf: &mut Bytes) -> Result<Equippable, ComponentReadError> {
    let slot = EquipmentSlot::from_network_id(read_varint(buf)?);
    skip_optional_sound(buf)?; // equipSound
    read_nullable(buf, read_string)?; // model
    read_nullable(buf, read_string)?; // cameraOverlay
    let equippable = Equippable {
        slot,
        allowed_entities: read_nullable(buf, read_holder_set)?,
        dispensable: read_bool(buf)?,
        swappable: read_bool(buf)?,
        damage_on_hurt: read_bool(buf)?,
        equip_on_interact: read_bool(buf)?,
        can_be_sheared: read_bool(buf)?,
    };
    skip_optional_sound(buf)?; // shearingSound
    Ok(equippable)
}

/// Skip a sound reference
fn skip_sound(buf: &mut Bytes) -> Result<(), ComponentReadError> {
    crate::data::Sound::read(buf)?;
    Ok(())
}

/// Walks MCProtocolLib's boolean-prefixed nullable `Sound` encoding.
fn skip_optional_sound(buf: &mut Bytes) -> Result<(), ComponentReadError> {
    read_nullable(buf, skip_sound)?;
    Ok(())
}

/// Ported from: `ItemTypes.readKineticCondition`
fn read_kinetic_condition(buf: &mut Bytes) -> Result<KineticWeaponCondition, ComponentReadError> {
    Ok(KineticWeaponCondition {
        max_duration_ticks: read_varint(buf)?,
        min_speed: buf.try_get_f32()?,
        min_relative_speed: buf.try_get_f32()?,
    })
}

/// Skip an optional item stack (recursive structure)
///
/// New format since 1.20.5+:
/// - count (VarInt): if <= 0, no item (empty slot)
/// - item_id (VarInt): item type ID
/// - data_components (DataComponentPatch): item components
///
/// Ported from: org/geysermc/mcprotocollib/protocol/codec/MinecraftTypes.java
/// See: readOptionalItemStack method
pub fn skip_optional_item_stack(buf: &mut Bytes) -> Result<(), ComponentReadError> {
    let count = read_varint(buf)?;
    if count <= 0 {
        return Ok(());
    }
    let _ = read_varint(buf)?; // item_id
    skip_data_component_patch(buf)
}

/// Skip an "item stack template" (protocol 775 / 26.1+).
///
/// Unlike [`skip_optional_item_stack`], this format has no "empty" sentinel - the item id,
/// count, and data component patch are always present, id first.
///
/// Ported from: `MinecraftTypes.readItemStackTemplate` in MCProtocolLib
/// (`upstream/GeyserMC/MCProtocolLib/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/codec/MinecraftTypes.java`).
/// New in 26.1: replaces `readOptionalItemStack`/`readItemStack` for several fields, e.g.
/// `ClientboundUpdateAdvancementsPacket`'s advancement display icon.
pub fn skip_item_stack_template(buf: &mut Bytes) -> Result<(), ComponentReadError> {
    let _ = read_varint(buf)?; // item id
    let _ = read_varint(buf)?; // count
    skip_data_component_patch(buf)
}

/// Reads a component-owned item-stack template without discarding its patch.
pub(crate) fn read_item_stack_template(buf: &mut Bytes) -> Result<ItemStackTemplate, ComponentReadError> {
    let item_id = read_varint(buf)?;
    let count = read_varint(buf)?;
    let data_components = read_data_component_patch(buf)?;
    Ok(ItemStackTemplate { item_id, count, data_components })
}

/// Ported from: `MinecraftTypes.writeItemStackTemplate`
pub(crate) fn write_item_stack_template(buf: &mut BytesMut, stack: &ItemStackTemplate) {
    write_varint(buf, stack.item_id);
    write_varint(buf, stack.count);
    write_data_component_patch(buf, &stack.data_components, false);
}

/// The items in the slots of a `minecraft:container` component
///
/// Ported from: `DataComponentTypes.CONTAINER`
pub fn read_container(mut value: Bytes) -> Result<Vec<Option<ItemStackTemplate>>, ComponentReadError> {
    read_list_max(&mut value, 256, |value| read_nullable(value, read_item_stack_template))
}

/// Ported from: `MinecraftTypes.readResolvableProfile`
pub(crate) fn read_resolvable_profile(buf: &mut Bytes) -> Result<ResolvableProfile, ComponentReadError> {
    let dynamic = !read_bool(buf)?;
    let read_uuid = |buf: &mut Bytes| {
        let id = buf.try_get_u128().map_err(|_| ComponentReadError::BufferTooShort)?;
        Ok(uuid::Uuid::from_u128(id))
    };
    let (uuid, name) = if dynamic {
        let name = read_nullable(buf, read_string)?;
        (read_nullable(buf, read_uuid)?, name)
    } else {
        (Some(read_uuid(buf)?), Some(read_string(buf)?))
    };
    let properties = (0..read_varint(buf)?)
        .map(|_| {
            Ok(ProfileProperty {
                name: read_string(buf)?,
                value: read_string(buf)?,
                signature: read_nullable(buf, read_string)?,
            })
        })
        .collect::<Result<_, ComponentReadError>>()?;
    let skin = ProfileSkin {
        body: read_nullable(buf, read_string)?,
        cape: read_nullable(buf, read_string)?,
        elytra: read_nullable(buf, read_string)?,
        slim: read_nullable(buf, read_bool)?,
    };
    Ok(ResolvableProfile { name, uuid, properties, dynamic, skin })
}

/// Ported from: `MinecraftTypes.writeResolvableProfile`
pub(crate) fn write_resolvable_profile(buf: &mut BytesMut, profile: &ResolvableProfile) {
    use crate::packet::{write_bool, write_list, write_nullable, write_uuid};

    write_bool(buf, !profile.dynamic);
    if profile.dynamic {
        write_nullable(buf, profile.name.as_deref(), write_string);
        write_nullable(buf, profile.uuid, write_uuid);
    } else {
        write_uuid(buf, profile.uuid.unwrap_or_default());
        write_string(buf, profile.name.as_deref().unwrap_or_default());
    }
    write_list(buf, &profile.properties, |buf, property| {
        write_string(buf, &property.name);
        write_string(buf, &property.value);
        write_nullable(buf, property.signature.as_deref(), write_string);
    });
    for texture in [&profile.skin.body, &profile.skin.cape, &profile.skin.elytra] {
        write_nullable(buf, texture.as_deref(), write_string);
    }
    write_nullable(buf, profile.skin.slim, write_bool);
}

fn read_nullable<T>(
    buf: &mut Bytes,
    read: impl FnOnce(&mut Bytes) -> Result<T, ComponentReadError>,
) -> Result<Option<T>, ComponentReadError> {
    read_bool(buf)?.then(|| read(buf)).transpose()
}

fn read_bool(buf: &mut Bytes) -> Result<bool, ComponentReadError> {
    buf.try_get_u8().map(|value| value != 0).map_err(|_| ComponentReadError::BufferTooShort)
}

/// Skip a data component patch (list of components)
pub fn skip_data_component_patch(buf: &mut Bytes) -> Result<(), ComponentReadError> {
    let non_null_count = read_count(buf)?;
    let null_count = read_count(buf)?;

    // Skip non-null components
    for _ in 0..non_null_count {
        let component_id = read_varint(buf)?;
        skip_component_value(buf, component_id)?;
    }

    // Null components are just type IDs to remove
    for _ in 0..null_count {
        read_component_type(buf)?;
    }

    Ok(())
}

/// Read the components that an item adds and removes. A removed component is not the same as a
/// missing one, which the item gets from its default components.
///
/// Ported from: `MinecraftTypes.readDataComponentPatch`
pub fn read_data_component_patch(buf: &mut Bytes) -> Result<DataComponents, ComponentReadError> {
    read_component_patch(buf, false)
}

/// Reads what [`write_data_component_patch`] writes for an `untrusted` item
pub fn read_untrusted_component_patch(
    buf: &mut Bytes,
) -> Result<DataComponents, ComponentReadError> {
    read_component_patch(buf, true)
}

fn read_component_patch(
    buf: &mut Bytes,
    untrusted: bool,
) -> Result<DataComponents, ComponentReadError> {
    let non_null_count = read_count(buf)?;
    let null_count = read_count(buf)?;

    let mut components = DataComponents::new();
    read_components(buf, non_null_count, untrusted, &mut components)?;
    for _ in 0..null_count {
        components.mark_removed(read_component_type(buf)?);
    }

    Ok(components)
}

/// The components an item must have to be accepted as a payment
///
/// Ported from: `MinecraftTypes.readExactComponentMatcher`
pub(crate) fn read_exact_component_matcher(buf: &mut Bytes) -> Result<DataComponents, ComponentReadError> {
    let count = read_count(buf)?;
    let mut components = DataComponents::new();
    read_components(buf, count, false, &mut components)?;
    Ok(components)
}

fn read_components(
    buf: &mut Bytes,
    count: usize,
    untrusted: bool,
    components: &mut DataComponents,
) -> Result<(), ComponentReadError> {
    for _ in 0..count {
        let component_type = read_component_type(buf)?;
        if untrusted {
            read_varint(buf)?; // length
        }
        let start = buf.clone();
        let value = read_component_value(buf, component_type)?;
        let wire = start.slice(..start.len() - buf.len());
        match value {
            Some(value) => {
                components.put(component_type, value);
                components.wire.insert(component_type, wire.to_vec().into_boxed_slice());
            }
            // Its presence and content still matter: two stacks only merge if all of their
            // components are the same
            None => components.put(component_type, DataComponentValue::Raw(wire.to_vec())),
        }
    }
    Ok(())
}

fn read_component_type(buf: &mut Bytes) -> Result<DataComponentType, ComponentReadError> {
    let id = read_varint(buf)?;
    DataComponentType::from_id(id).ok_or(ComponentReadError::UnknownComponentType(id))
}

/// Writes a component patch.
///
/// The data of `untrusted` components, those that a client made up, has its length in front.
///
/// Ported from: `MinecraftTypes.writeDataComponentPatch`
pub fn write_data_component_patch(buf: &mut BytesMut, patch: &DataComponents, untrusted: bool) {
    let values = encoded_components(patch);
    let mut removed: Vec<i32> = patch.removed.iter().map(|removed| *removed as i32).collect();
    removed.sort_unstable();

    write_varint(buf, values.len() as i32);
    write_varint(buf, removed.len() as i32);
    for (id, data) in values {
        write_varint(buf, id);
        if untrusted {
            write_varint(buf, data.len() as i32);
        }
        buf.put_slice(&data);
    }
    for id in removed {
        write_varint(buf, id);
    }
}

/// Ported from: `MinecraftTypes.writeExactComponentMatcher`
pub(crate) fn write_exact_component_matcher(buf: &mut BytesMut, components: &DataComponents) {
    let values = encoded_components(components);
    write_varint(buf, values.len() as i32);
    for (id, data) in values {
        write_varint(buf, id);
        buf.put_slice(&data);
    }
}

/// The bytes of the components, ordered by their id
fn encoded_components(patch: &DataComponents) -> Vec<(i32, BytesMut)> {
    let mut values = Vec::with_capacity(patch.components.len());
    for (component_type, value) in &patch.components {
        let mut data = BytesMut::new();
        match patch.wire.get(component_type) {
            Some(wire) => data.put_slice(wire),
            None => {
                if let Err(error) = write_component_value(&mut data, *component_type, value) {
                    tracing::warn!("Item loses a component: {error}");
                    continue;
                }
            }
        }
        values.push((*component_type as i32, data));
    }
    values.sort_unstable_by_key(|(id, _)| *id);
    values
}

/// Writes the value of a component that didn't come from the server. Only those that items of
/// Bedrock are translated to can be written.
///
/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/item/component/DataComponentTypes.java
/// Ported from: org/geysermc/mcprotocollib/protocol/codec/MinecraftTypes.java
fn write_component_value(
    buf: &mut BytesMut,
    component_type: DataComponentType,
    value: &DataComponentValue,
) -> Result<(), ComponentReadError> {
    match value {
        DataComponentValue::Int(value) => match component_type {
            DataComponentType::DyedColor => buf.put_i32(*value),
            _ => write_varint(buf, *value),
        },
        DataComponentValue::Float(value) => buf.put_f32(*value),
        DataComponentValue::Bool(value) => buf.put_u8(u8::from(*value)),
        DataComponentValue::String(value) => write_string(buf, value),
        DataComponentValue::TextComponent(json) => {
            write_nbt(buf, &NbtComponentSerializer::json_component_to_tag(json));
        }
        DataComponentValue::Unit => {}
        DataComponentValue::Raw(value) => buf.put_slice(value),
        DataComponentValue::Enchantments(value) => {
            write_varint(buf, value.enchantments.len() as i32);
            for enchantment in &value.enchantments {
                write_varint(buf, enchantment.id);
                write_varint(buf, enchantment.level);
            }
        }
        DataComponentValue::PotionContents(value) => {
            buf.put_u8(u8::from(value.potion_id >= 0));
            if value.potion_id >= 0 {
                write_varint(buf, value.potion_id);
            }
            // Java treats every negative color as none
            buf.put_u8(u8::from(value.custom_color >= 0));
            if value.custom_color >= 0 {
                buf.put_i32(value.custom_color);
            }
            write_varint(buf, 0); // effects
            buf.put_u8(0); // name
        }
        DataComponentValue::Instrument(InstrumentHolder::RegistryId(id)) => {
            write_varint(buf, id + 1);
        }
        DataComponentValue::TooltipDisplay(value) => {
            buf.put_u8(u8::from(value.split_lines));
            buf.put_u8(u8::from(value.hide_tooltip));
            write_varint(buf, value.hidden_components.len() as i32);
            for hidden in &value.hidden_components {
                write_varint(buf, *hidden as i32);
            }
        }
        DataComponentValue::ItemStackList(stacks) => {
            write_varint(buf, stacks.len() as i32);
            for stack in stacks {
                write_item_stack_template(buf, stack);
            }
        }
        DataComponentValue::PotDecorations(value) => {
            for side in [&value.back, &value.left, &value.right, &value.front] {
                crate::packet::write_nullable(buf, side.as_ref(), write_item_stack_template);
            }
        }
        _ => {
            return Err(ComponentReadError::InvalidData(format!(
                "{component_type:?} can't be written"
            )))
        }
    }
    Ok(())
}

/// Skip the value of a component
pub fn skip_component_value(buf: &mut Bytes, component_id: i32) -> Result<(), ComponentReadError> {
    let component_type = DataComponentType::from_id(component_id)
        .ok_or(ComponentReadError::UnknownComponentType(component_id))?;
    read_component_value(buf, component_type)?;
    Ok(())
}

/// Reads the value of a component. There is no value if no logic needs one yet, but its bytes are
/// read all the same.
///
/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/item/component/ItemTypes.java
fn read_component_value(
    buf: &mut Bytes,
    component_type: DataComponentType,
) -> Result<Option<DataComponentValue>, ComponentReadError> {
    use DataComponentType as Type;
    use DataComponentValue as Value;

    Ok(Some(match component_type {
        Type::MaxStackSize
        | Type::MaxDamage
        | Type::Damage
        | Type::DamageType
        | Type::Rarity
        | Type::RepairCost
        | Type::Enchantable
        | Type::AdditionalTradeCost
        | Type::BlockTransformer
        | Type::VillagerFood
        | Type::Dye
        | Type::MapId
        | Type::MapPostProcessing
        | Type::OminousBottleAmplifier
        | Type::BaseColor
        | Type::VillagerVariant
        | Type::WolfVariant
        | Type::WolfSoundVariant
        | Type::WolfCollar
        | Type::FoxVariant
        | Type::SalmonSize
        | Type::ParrotVariant
        | Type::TropicalFishPattern
        | Type::TropicalFishBaseColor
        | Type::TropicalFishPatternColor
        | Type::MooshroomVariant
        | Type::RabbitVariant
        | Type::PigVariant
        | Type::PigSoundVariant
        | Type::CowVariant
        | Type::CowSoundVariant
        | Type::ChickenVariant
        | Type::ChickenSoundVariant
        | Type::ZombieNautilusVariant
        | Type::FrogVariant
        | Type::HorseVariant
        | Type::LlamaVariant
        | Type::AxolotlVariant
        | Type::CatVariant
        | Type::CatSoundVariant
        | Type::CatCollar
        | Type::SheepColor
        | Type::ShulkerColor
        | Type::ProvidesPotteryPattern
        | Type::CushionColor => Value::Int(read_varint(buf)?),
        Type::DyedColor => Value::Int(buf.try_get_i32()?),
        Type::Unbreakable => Value::Unit,
        Type::EnchantmentGlintOverride => Value::Bool(read_bool(buf)?),
        Type::ItemModel => Value::String(read_string(buf)?),
        Type::CustomName | Type::ItemName => Value::TextComponent(read_text_component(buf)?),
        Type::Lore => Value::StringList(read_list_max(buf, 256, read_text_component)?),
        Type::UseEffects => Value::UseEffects(UseEffects {
            can_sprint: read_bool(buf)?,
            interact_vibrations: read_bool(buf)?,
            speed_multiplier: buf.try_get_f32()?,
        }),
        Type::Enchantments | Type::StoredEnchantments => Value::Enchantments(ItemEnchantments {
            enchantments: read_list(buf, |buf| {
                Ok(Enchantment { id: read_varint(buf)?, level: read_varint(buf)? })
            })?,
            show_in_tooltip: true,
        }),
        Type::CanPlaceOn | Type::CanBreak => {
            let predicates = read_list(buf, read_block_predicate)?;
            Value::AdventureModePredicate(AdventureModePredicate { predicates })
        }
        Type::AttributeModifiers => {
            let modifiers = read_list(buf, read_attribute_modifier)?;
            Value::AttributeModifiers(ItemAttributeModifiers { modifiers })
        }
        Type::CustomModelData => Value::CustomModelData(CustomModelData {
            floats: read_list(buf, |buf| Ok(buf.try_get_f32()?))?,
            bools: read_list(buf, read_bool)?,
            strings: read_list(buf, read_string)?,
            colors: read_list(buf, |buf| Ok(buf.try_get_i32()?))?,
        }),
        Type::TooltipDisplay => Value::TooltipDisplay(TooltipDisplay {
            split_lines: read_bool(buf)?,
            hide_tooltip: read_bool(buf)?,
            hidden_components: read_list(buf, read_component_type)?,
        }),
        Type::Food => Value::Food(FoodProperties {
            nutrition: read_varint(buf)?,
            saturation: buf.try_get_f32()?,
            can_always_eat: read_bool(buf)?,
        }),
        Type::Consumable => {
            let consume_seconds = buf.try_get_f32()?;
            let animation = read_varint(buf)?;
            skip_optional_sound(buf)?;
            read_bool(buf)?; // hasConsumeParticles
            read_list(buf, skip_consume_effect)?;
            Value::Consumable(Consumable { consume_seconds, animation })
        }
        Type::UseCooldown => Value::UseCooldown(UseCooldown {
            seconds: buf.try_get_f32()?,
            cooldown_group: read_nullable(buf, read_string)?,
        }),
        Type::Tool => Value::Tool(ToolData {
            rules: read_list(buf, |buf| {
                Ok(ToolRule {
                    blocks: read_holder_set(buf)?,
                    speed: read_nullable(buf, |buf| Ok(buf.try_get_f32()?))?,
                    correct_for_drops: read_nullable(buf, read_bool)?,
                })
            })?,
            default_mining_speed: buf.try_get_f32()?,
            damage_per_block: read_varint(buf)?,
            can_destroy_blocks_in_creative: read_bool(buf)?,
        }),
        Type::AttackRange => {
            let range = AttackRange {
                min_reach: buf.try_get_f32()?,
                max_reach: buf.try_get_f32()?,
                min_creative_reach: buf.try_get_f32()?,
                max_creative_reach: buf.try_get_f32()?,
                hitbox_margin: buf.try_get_f32()?,
            };
            buf.try_get_f32()?; // mobFactor
            Value::AttackRange(range)
        }
        Type::Equippable => Value::Equippable(read_equippable(buf)?),
        Type::Repairable => Value::Repairable(read_holder_set(buf)?),
        // Bedrock only needs to know that the weapon is piercing
        Type::PiercingWeapon => {
            read_bool(buf)?; // dealsKnockback
            read_bool(buf)?; // dismounts
            skip_optional_sound(buf)?;
            skip_optional_sound(buf)?; // hitSound
            Value::Unit
        }
        Type::KineticWeapon => {
            read_varint(buf)?; // contactCooldownTicks
            let delay_ticks = read_varint(buf)?;
            let dismount_conditions = read_nullable(buf, read_kinetic_condition)?;
            read_nullable(buf, read_kinetic_condition)?; // knockbackConditions
            read_nullable(buf, read_kinetic_condition)?; // damageConditions
            buf.try_get_f32()?; // forwardMovement
            buf.try_get_f32()?; // damageMultiplier
            skip_optional_sound(buf)?;
            skip_optional_sound(buf)?; // hitSound
            Value::KineticWeapon(KineticWeapon { delay_ticks, dismount_conditions })
        }
        Type::AttackAnimation | Type::InteractAnimation => {
            Value::SwingAnimation(SwingAnimation::read(buf)?)
        }
        Type::ChargedProjectiles => {
            Value::ItemStackList(read_list_max(buf, 1024, read_item_stack_template)?)
        }
        Type::BundleContents => Value::ItemStackList(read_list(buf, read_item_stack_template)?),
        Type::PotionContents => {
            let potion_id = read_nullable(buf, read_varint)?.unwrap_or(-1);
            let custom_color = read_nullable(buf, |buf| Ok(buf.try_get_i32()?))?.unwrap_or(-1);
            read_list(buf, skip_mob_effect_instance)?; // customEffects
            read_nullable(buf, read_string)?; // customName
            Value::PotionContents(PotionContents { potion_id, custom_color })
        }
        Type::Trim => Value::Trim(read_armor_trim(buf)?),
        Type::Instrument => Value::Instrument(read_instrument_holder(buf)?),
        Type::ProvidesTrimMaterial => {
            Value::ProvidesTrimMaterial(read_trim_material_holder(buf)?)
        }
        Type::JukeboxPlayable => Value::JukeboxPlayable(read_jukebox_song_holder(buf)?),
        Type::Profile => Value::Profile(read_resolvable_profile(buf)?),
        Type::PotDecorations => {
            let mut side = || read_nullable(buf, read_item_stack_template);
            Value::PotDecorations(Box::new(PotDecorations {
                back: side()?,
                left: side()?,
                right: side()?,
                front: side()?,
            }))
        }

        // Components that no logic reads
        Type::CreativeSlotLock | Type::Glider | Type::Waxed => return Ok(None),
        Type::CustomData
        | Type::MapDecorations
        | Type::DebugStickState
        | Type::BucketEntityData
        | Type::Lock
        | Type::ContainerLoot => return skip_tag(buf, NBT_COMPOUND).map(|()| None),
        Type::Recipes => return skip_tag(buf, NBT_LIST).map(|()| None),
        Type::DispenseBehavior => {
            check_tag(buf)?;
            return skip_nbt(buf).map(|()| None);
        }
        Type::IntangibleProjectile => return skip_nbt(buf).map(|()| None),
        Type::MinimumAttackCharge | Type::PotionDurationScale => {
            buf.try_get_f32()?;
            return Ok(None);
        }
        Type::TooltipStyle | Type::NoteBlockSound => return read_string(buf).map(|_| None),
        Type::UseRemainder | Type::SulfurCubeContent => {
            return skip_item_stack_template(buf).map(|()| None)
        }
        Type::DamageResistant | Type::ProvidesBannerPatterns => {
            return read_holder_set(buf).map(|_| None)
        }
        Type::Weapon => {
            read_varint(buf)?; // itemDamagePerAttack
            buf.try_get_f32()?; // disableBlockingForSeconds
            return Ok(None);
        }
        Type::DeathProtection => return read_list(buf, skip_consume_effect).map(|_| None),
        Type::BlocksAttacks => {
            buf.try_get_f32()?; // blockDelaySeconds
            buf.try_get_f32()?; // disableCooldownScale
            read_list(buf, |buf| {
                buf.try_get_f32()?; // horizontalBlockingAngle
                read_nullable(buf, read_holder_set)?; // type
                buf.try_get_f32()?; // base
                buf.try_get_f32()?; // factor
                Ok(())
            })?;
            for _item_damage in ["threshold", "base", "factor"] {
                buf.try_get_f32()?;
            }
            read_nullable(buf, read_holder_set)?; // bypassedBy
            skip_optional_sound(buf)?; // blockSound
            skip_optional_sound(buf)?; // disableSound
            return Ok(None);
        }
        Type::SuspiciousStewEffects => {
            read_list(buf, |buf| {
                read_varint(buf)?; // mobEffectId
                read_varint(buf) // duration
            })?;
            return Ok(None);
        }
        Type::WritableBookContent => {
            read_list(buf, |buf| read_filterable(buf, read_string))?;
            return Ok(None);
        }
        Type::WrittenBookContent => {
            read_filterable(buf, read_string)?; // title
            read_string(buf)?; // author
            read_varint(buf)?; // generation
            read_list(buf, |buf| read_filterable(buf, read_text_component))?; // pages
            read_bool(buf)?; // resolved
            return Ok(None);
        }
        Type::EntityData => {
            read_entity_type(buf)?;
            return skip_tag(buf, NBT_COMPOUND).map(|()| None);
        }
        Type::BlockEntityData => {
            let id = read_varint(buf)?;
            if super::level::BlockEntityType::from_id(id).is_none() {
                return Err(ComponentReadError::InvalidData(format!("Unknown block entity {id}")));
            }
            return skip_tag(buf, NBT_COMPOUND).map(|()| None);
        }
        Type::LodestoneTracker => {
            read_nullable(buf, |buf| {
                read_string(buf)?; // dimension
                Ok(buf.try_get_i64()?) // position
            })?;
            read_bool(buf)?; // tracked
            return Ok(None);
        }
        Type::FireworkExplosion => return skip_firework_explosion(buf).map(|()| None),
        Type::Fireworks => {
            read_varint(buf)?; // flightDuration
            return read_list(buf, skip_firework_explosion).map(|_| None);
        }
        Type::BannerPatterns => {
            read_list(buf, |buf| {
                if read_varint(buf)? == 0 {
                    read_string(buf)?; // assetId
                    read_string(buf)?; // translationKey
                }
                read_varint(buf) // colorId
            })?;
            return Ok(None);
        }
        Type::Container => {
            read_list_max(buf, 256, |buf| read_nullable(buf, skip_item_stack_template))?;
            return Ok(None);
        }
        Type::BlockState => {
            read_list(buf, |buf| {
                read_string(buf)?; // name
                read_string(buf) // value
            })?;
            return Ok(None);
        }
        Type::Bees => {
            read_list(buf, |buf| {
                read_entity_type(buf)?;
                skip_tag(buf, NBT_COMPOUND)?;
                read_varint(buf)?; // ticksInHive
                read_varint(buf) // minTicksInHive
            })?;
            return Ok(None);
        }
        Type::BreakSound => return skip_sound(buf).map(|()| None),
        Type::Compostable => return skip_resolvable_number(buf).map(|()| None),
        Type::CookingFuel | Type::BrewingFuel => {
            skip_resolvable_number(buf)?; // burnTime or uses
            skip_resolvable_number(buf)?; // speedMultiplier
            return Ok(None);
        }
        Type::MobVisibility => {
            read_holder_set(buf)?; // targetingEntityTypes
            buf.try_get_f32()?; // visibility
            return Ok(None);
        }
        Type::PaintingVariant => {
            if read_varint(buf)? == 0 {
                read_varint(buf)?; // width
                read_varint(buf)?; // height
                read_string(buf)?; // assetId
                read_nullable(buf, read_text_component)?; // title
                read_nullable(buf, read_text_component)?; // author
            }
            return Ok(None);
        }
        Type::SignTextFront | Type::SignTextBack => {
            for _message in 0..4 {
                read_text_component(buf)?;
            }
            if read_bool(buf)? {
                for _filtered_message in 0..4 {
                    read_text_component(buf)?;
                }
            }
            read_varint(buf)?; // color
            read_bool(buf)?; // hasGlowingText
            return Ok(None);
        }
    }))
}

/// Ported from: `ItemTypes.readItemAttributeModifiers`
fn read_attribute_modifier(buf: &mut Bytes) -> Result<ItemAttributeModifierEntry, ComponentReadError> {
    let attribute = read_varint(buf)?;
    let id = read_string(buf)?;
    let amount = buf.try_get_f64()?;
    let operation = match read_varint(buf)? {
        0 => AttributeModifierOperation::Add,
        1 => AttributeModifierOperation::AddMultipliedBase,
        2 => AttributeModifierOperation::AddMultipliedTotal,
        other => {
            return Err(ComponentReadError::InvalidData(format!(
                "invalid attribute modifier operation {other}"
            )))
        }
    };
    let slot = match read_varint(buf)? {
        0 => EquipmentSlotGroup::Any,
        1 => EquipmentSlotGroup::MainHand,
        2 => EquipmentSlotGroup::OffHand,
        3 => EquipmentSlotGroup::Hand,
        4 => EquipmentSlotGroup::Feet,
        5 => EquipmentSlotGroup::Legs,
        6 => EquipmentSlotGroup::Chest,
        7 => EquipmentSlotGroup::Head,
        8 => EquipmentSlotGroup::Armor,
        9 => EquipmentSlotGroup::Body,
        10 => EquipmentSlotGroup::Saddle,
        other => {
            return Err(ComponentReadError::InvalidData(format!(
                "invalid equipment slot group {other}"
            )))
        }
    };
    let display = match read_varint(buf)? {
        1 => AttributeModifierDisplay::Hidden,
        2 => AttributeModifierDisplay::Override(read_text_component(buf)?),
        _ => AttributeModifierDisplay::Default,
    };
    Ok(ItemAttributeModifierEntry { attribute, id, amount, operation, slot, display })
}

/// Ported from: `ItemTypes.readFilterable`
fn read_filterable<T>(
    buf: &mut Bytes,
    read: fn(&mut Bytes) -> Result<T, ComponentReadError>,
) -> Result<Filterable<T>, ComponentReadError> {
    Ok(Filterable { raw: read(buf)?, filtered: read_nullable(buf, read)? })
}

/// Ported from: `ItemTypes.readEntityType`
fn read_entity_type(buf: &mut Bytes) -> Result<super::EntityType, ComponentReadError> {
    let id = read_varint(buf)?;
    super::EntityType::from_id(id as u32)
        .ok_or_else(|| ComponentReadError::InvalidData(format!("Unknown entity type {id}")))
}

/// Ported from: `ItemTypes.readFireworkExplosion`
fn skip_firework_explosion(buf: &mut Bytes) -> Result<(), ComponentReadError> {
    read_varint(buf)?; // shapeId
    read_list(buf, |buf| Ok(buf.try_get_i32()?))?; // colors
    read_list(buf, |buf| Ok(buf.try_get_i32()?))?; // fadeColors
    read_bool(buf)?; // hasTrail
    read_bool(buf)?; // hasTwinkle
    Ok(())
}

/// An integer or float with four bytes, or the name of the number provider that knows it
///
/// Ported from: `MinecraftTypes.readResolvableInt` and `MinecraftTypes.readResolvableFloat`
fn skip_resolvable_number(buf: &mut Bytes) -> Result<(), ComponentReadError> {
    if read_bool(buf)? {
        buf.try_get_i32()?;
    } else {
        read_string(buf)?;
    }
    Ok(())
}

/// Read the `DataComponentTypes.TRIM` component value (`ArmorTrim`).
///
/// Ported from: `ItemTypes.readArmorTrim` in
/// `upstream/GeyserMC/MCProtocolLib/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/data/game/item/component/ItemTypes.java`:
/// `Holder<TrimMaterial> material = MinecraftTypes.readHolder(buf, ItemTypes::readTrimMaterial);`
/// `Holder<TrimPattern> pattern = MinecraftTypes.readHolder(buf, ItemTypes::readTrimPattern);`
pub fn read_armor_trim(buf: &mut Bytes) -> Result<ArmorTrim, ComponentReadError> {
    let material = read_trim_material_holder(buf)?;
    let pattern = super::recipe::TrimPatternHolder::read(buf)?;
    Ok(ArmorTrim { material, pattern })
}

/// Read a `Holder<ArmorTrim.TrimMaterial>` from the wire.
///
/// Ported from: `MinecraftTypes.readHolder` (`org/geysermc/mcprotocollib/protocol/codec/MinecraftTypes.java`)
/// with `ItemTypes::readTrimMaterial` (same file as [`read_armor_trim`]) as the custom-value
/// reader.
///
/// Format:
/// - VarInt `registryId`: `0` = custom (inline data follows), `> 0` = registry ID (value - 1)
/// - If custom: `paletteId` (resource location), `description` (NBT-encoded text component)
fn read_trim_material_holder(buf: &mut Bytes) -> Result<TrimMaterialHolder, ComponentReadError> {
    let registry_id = read_varint(buf)?;
    if registry_id == 0 {
        let palette_id = read_string(buf)?;

        // `description` is an NBT-encoded text component. `skip_nbt` only advances the
        // cursor, so snapshot the buffer first and slice out exactly the bytes it consumed -
        // mirrors `read_trim_pattern_holder`'s identical treatment of its own `description`.
        let before_description = buf.clone();
        let start_len = buf.len();
        skip_text_component(buf)?;
        let consumed = start_len - buf.len();
        let description = before_description.slice(0..consumed).to_vec();

        Ok(TrimMaterialHolder::Custom(TrimMaterial {
            palette_id,
            description,
        }))
    } else {
        Ok(TrimMaterialHolder::RegistryId(registry_id - 1))
    }
}

/// Read a `Holder<Instrument>` from the wire (`DataComponentTypes.INSTRUMENT`, new in 26.1).
///
/// Ported from: `ItemTypes.readInstrument` in
/// `upstream/GeyserMC/MCProtocolLib/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/data/game/item/component/ItemTypes.java`,
/// wrapped the same way [`read_trim_material_holder`] wraps `ItemTypes::readTrimMaterial` via
/// `MinecraftTypes.readHolder`.
///
/// Format:
/// - VarInt `registryId`: `0` = custom (inline data follows), `> 0` = registry ID (value - 1)
/// - If custom: `soundEvent` (Sound), `useDuration` (float), `range` (float), `durabilityDamage`
///   (VarInt), `description` (NBT-encoded text component)
pub fn read_instrument_holder(buf: &mut Bytes) -> Result<InstrumentHolder, ComponentReadError> {
    let registry_id = read_varint(buf)?;
    if registry_id == 0 {
        let sound_event = crate::data::Sound::read(buf).map_err(|e| {
            ComponentReadError::InvalidData(format!("failed to read instrument sound: {e}"))
        })?;
        if buf.remaining() < 8 {
            return Err(ComponentReadError::BufferTooShort);
        }
        let use_duration = buf.try_get_f32()?;
        let range = buf.try_get_f32()?;
        let durability_damage = read_varint(buf)?;
        let description = read_text_component(buf)?;
        Ok(InstrumentHolder::Custom(Instrument {
            sound_event,
            use_duration,
            range,
            durability_damage,
            description,
        }))
    } else {
        Ok(InstrumentHolder::RegistryId(registry_id - 1))
    }
}

/// Read a `Holder<JukeboxSong>` from the wire (`DataComponentTypes.JUKEBOX_PLAYABLE`, new shape
/// in 26.1).
///
/// Ported from: `ItemTypes.readJukeboxSong` in
/// `upstream/GeyserMC/MCProtocolLib/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/data/game/item/component/ItemTypes.java`,
/// wrapped the same way [`read_trim_material_holder`] wraps `ItemTypes::readTrimMaterial`.
///
/// Format:
/// - VarInt `registryId`: `0` = custom (inline data follows), `> 0` = registry ID (value - 1)
/// - If custom: `soundEvent` (Sound), `description` (NBT-encoded text component),
///   `lengthInSeconds` (float), `comparatorOutput` (VarInt)
pub fn read_jukebox_song_holder(buf: &mut Bytes) -> Result<JukeboxSongHolder, ComponentReadError> {
    let registry_id = read_varint(buf)?;
    if registry_id == 0 {
        let sound_event = crate::data::Sound::read(buf).map_err(|e| {
            ComponentReadError::InvalidData(format!("failed to read jukebox song sound: {e}"))
        })?;
        let description = read_text_component(buf)?;
        if buf.remaining() < 4 {
            return Err(ComponentReadError::BufferTooShort);
        }
        let length_in_seconds = buf.try_get_f32()?;
        let comparator_output = read_varint(buf)?;
        Ok(JukeboxSongHolder::Custom(JukeboxSong {
            sound_event,
            description,
            length_in_seconds,
            comparator_output,
        }))
    } else {
        Ok(JukeboxSongHolder::RegistryId(registry_id - 1))
    }
}

/// Ported from: `ItemTypes.readConsumeEffect`
fn skip_consume_effect(buf: &mut Bytes) -> Result<(), ComponentReadError> {
    match read_varint(buf)? {
        // ApplyEffects
        0 => {
            read_list(buf, skip_mob_effect_instance)?;
            buf.try_get_f32()?; // probability
        }
        // RemoveEffects
        1 => {
            read_holder_set(buf)?;
        }
        // ClearAllEffects
        2 => {}
        // TeleportRandomly
        3 => {
            buf.try_get_f32()?; // diameter
            read_bool(buf)?; // directionalParticles
        }
        // PlaySound
        4 => skip_sound(buf)?,
        other => {
            return Err(ComponentReadError::InvalidData(format!("Unknown consume effect type: {other}")))
        }
    }
    Ok(())
}

/// Ported from: `ItemTypes.readEffectInstance`
fn skip_mob_effect_instance(buf: &mut Bytes) -> Result<(), ComponentReadError> {
    let effect = read_varint(buf)?;
    if super::Effect::from_id(effect).is_none() {
        return Err(ComponentReadError::InvalidData(format!("Unknown effect {effect}")));
    }
    // Every effect may hide another one
    loop {
        read_varint(buf)?; // amplifier
        read_varint(buf)?; // duration
        read_bool(buf)?; // ambient
        read_bool(buf)?; // showParticles
        read_bool(buf)?; // showIcon
        if !read_bool(buf)? {
            return Ok(());
        }
    }
}

/// Skip data component matchers
fn skip_data_component_matchers(buf: &mut Bytes) -> Result<(), ComponentReadError> {
    for _exact_matcher in 0..read_count(buf)? {
        let component_type = read_component_type(buf)?;
        read_component_value(buf, component_type)?;
    }
    read_list_max(buf, 64, |buf| {
        read_bool(buf)?; // isPredicate
        read_varint(buf)?; // type
        skip_tag(buf, NBT_COMPOUND)
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nbt_strings_are_modified_utf8() {
        for text in ["plain", "ä§€", "emoji 😀!", "a\0b"] {
            let mut buf = BytesMut::new();
            write_nbt(&mut buf, &nbtx::Value::String(text.to_string()));
            assert_eq!(read_nbt(&mut buf.freeze()).unwrap(), nbtx::Value::String(text.to_string()));
        }
        // What `DataOutputStream.writeUTF` writes for an emoji
        assert_eq!(to_modified_utf8("😀"), [0xED, 0xA0, 0xBD, 0xED, 0xB8, 0x80]);
        assert_eq!(from_modified_utf8(&[0xC3]), None);
        assert_eq!(from_modified_utf8(&[0xF0, 0x9F, 0x98, 0x80]), None);
    }

    #[test]
    fn malformed_components_are_refused() {
        let read = |bytes: &[u8]| read_data_component_patch(&mut Bytes::copy_from_slice(bytes));
        assert!(read(&[1, 0, 123, 0]).is_err(), "unknown component");
        assert!(read(&[0, 1, 123]).is_err(), "unknown removed component");
        assert!(read(&[1, 0, 11, 0xFF, 0xFF, 0xFF, 0xFF, 0x0F]).is_err(), "negative list");
        assert!(read(&[1, 0, 6, 0]).is_err(), "a name must be a tag");
        // Lists in lists without an end
        let nested = [9u8, 0, 0, 0, 1].repeat(100_000);
        assert!(skip_nbt(&mut Bytes::from([&[9], nested.as_slice()].concat())).is_err());
        assert!(read_nbt(&mut Bytes::from([&[9], nested.as_slice()].concat())).is_err());
        for array in [7, 9, 11, 12] {
            let negative = [array, 1, 0xFF, 0xFF, 0xFF, 0xFF];
            let negative = if array == 9 { &negative[..] } else { &[array, 0xFF, 0xFF, 0xFF, 0xFF] };
            assert!(read_nbt(&mut Bytes::copy_from_slice(negative)).is_err());
            assert!(skip_nbt(&mut Bytes::copy_from_slice(negative)).is_err());
        }
    }

    #[test]
    fn test_data_components_basic() {
        let mut components = DataComponents::new();

        components.set_damage(10);
        assert_eq!(components.get_int(DataComponentType::Damage), Some(10));

        components.set_custom_name("Test Item".to_string());
        assert!(components.contains(DataComponentType::CustomName));
    }

    #[test]
    fn test_patch_removal_overrides_an_inherited_component() {
        let mut inherited = DataComponents::new();
        inherited.put(DataComponentType::MaxStackSize, DataComponentValue::Int(64));
        inherited.put(DataComponentType::Unbreakable, DataComponentValue::Unit);

        let mut patch = DataComponents::new();
        patch.mark_removed(DataComponentType::Unbreakable);
        patch.put(DataComponentType::MaxStackSize, DataComponentValue::Int(16));
        patch.apply_patch_to(&mut inherited);

        assert_eq!(inherited.get_int(DataComponentType::MaxStackSize), Some(16));
        assert!(!inherited.contains(DataComponentType::Unbreakable));
    }

    #[test]
    fn test_charged_projectiles_uses_item_stack_templates() {
        let mut bytes = Vec::new();
        bytes.extend(wire_varint(1)); // non-null component count
        bytes.extend(wire_varint(0)); // null component count
        bytes.extend(wire_varint(DataComponentType::ChargedProjectiles as i32));
        bytes.extend(wire_varint(1)); // list size
        bytes.extend(wire_varint(7)); // template item id
        bytes.extend(wire_varint(1)); // template count
        bytes.extend(wire_varint(0)); // template non-null patch count
        bytes.extend(wire_varint(0)); // template null patch count

        let mut buf = Bytes::from(bytes);
        let components = read_data_component_patch(&mut buf).expect("parse charged projectiles");
        assert_eq!(buf.remaining(), 0);
        assert!(matches!(
            components.get(DataComponentType::ChargedProjectiles),
            Some(DataComponentValue::ItemStackList(stacks)) if stacks.len() == 1 && stacks[0].item_id == 7 && stacks[0].count == 1
        ));
    }

    #[test]
    fn components_have_the_ids_of_java() {
        use DataComponentType::*;
        for (id, component) in [
            (40, AttackAnimation), (43, BlockTransformer), (49, MapId), (60, DebugStickState),
            (76, BaseColor), (85, Compostable), (107, ZombieNautilusVariant), (122, CushionColor),
        ] {
            assert_eq!(DataComponentType::from_id(id), Some(component));
        }
        assert_eq!(DataComponentType::from_id(123), None);
        assert_eq!(DataComponentType::from_key("minecraft:cushion/color"), Some(CushionColor));
        assert_eq!(DataComponentType::from_key("sign_text_front"), Some(SignTextFront));
    }

    #[test]
    fn test_use_cooldown_decodes_duration_and_optional_group() {
        let mut bytes = Vec::new();
        bytes.extend(wire_varint(1)); // non-null component count
        bytes.extend(wire_varint(0)); // null component count
        bytes.extend(wire_varint(DataComponentType::UseCooldown as i32));
        bytes.extend_from_slice(&1.5f32.to_be_bytes());
        bytes.push(1); // custom cooldown group present
        bytes.extend(wire_string("example:shared_shield"));

        let mut buf = Bytes::from(bytes);
        let components = read_data_component_patch(&mut buf).expect("parse use cooldown");
        assert_eq!(buf.remaining(), 0);
        assert!(matches!(
            components.get(DataComponentType::UseCooldown),
            Some(DataComponentValue::UseCooldown(UseCooldown {
                seconds,
                cooldown_group: Some(group),
            })) if *seconds == 1.5 && group == "example:shared_shield"
        ));
    }

    #[test]
    fn test_use_cooldown_decodes_missing_group() {
        let mut bytes = Vec::new();
        bytes.extend(wire_varint(1));
        bytes.extend(wire_varint(0));
        bytes.extend(wire_varint(DataComponentType::UseCooldown as i32));
        bytes.extend_from_slice(&0.5f32.to_be_bytes());
        bytes.push(0); // no custom cooldown group

        let mut buf = Bytes::from(bytes);
        let components = read_data_component_patch(&mut buf).expect("parse use cooldown");
        assert_eq!(buf.remaining(), 0);
        assert!(matches!(
            components.get(DataComponentType::UseCooldown),
            Some(DataComponentValue::UseCooldown(UseCooldown {
                seconds,
                cooldown_group: None,
            })) if *seconds == 0.5
        ));
    }

    #[test]
    fn test_writable_book() {
        let mut components = DataComponents::new();

        let book = WritableBookContent {
            pages: vec![
                Filterable::new("Page 1 content".to_string()),
                Filterable::new("Page 2 content".to_string()),
            ],
        };

        components.set_writable_book(book);

        let retrieved = components.get_writable_book().unwrap();
        assert_eq!(retrieved.pages.len(), 2);
        assert_eq!(retrieved.pages[0].raw, "Page 1 content");
    }

    #[test]
    fn test_enchantments() {
        let mut components = DataComponents::new();

        let enchants = ItemEnchantments {
            enchantments: vec![
                Enchantment { id: 0, level: 5 }, // Protection V
                Enchantment { id: 7, level: 3 }, // Efficiency III
            ],
            show_in_tooltip: true,
        };

        components.set_enchantments(enchants);

        let retrieved = components.get_enchantments().unwrap();
        assert_eq!(retrieved.enchantments.len(), 2);
        assert_eq!(retrieved.enchantments[0].level, 5);
    }

    #[test]
    fn attribute_modifiers_are_retained_as_a_typed_component() {
        let modifiers = ItemAttributeModifiers {
            modifiers: vec![ItemAttributeModifierEntry {
                attribute: 2,
                id: "minecraft:base_attack_damage".to_string(),
                amount: 3.0,
                operation: AttributeModifierOperation::Add,
                slot: EquipmentSlotGroup::MainHand,
                display: AttributeModifierDisplay::Default,
            }],
        };
        let mut components = DataComponents::new();
        components.put(
            DataComponentType::AttributeModifiers,
            DataComponentValue::AttributeModifiers(modifiers),
        );
        let entry = &components.get_attribute_modifiers().unwrap().modifiers[0];
        assert_eq!(entry.attribute, 2);
        assert_eq!(entry.id, "minecraft:base_attack_damage");
        assert_eq!(entry.slot, EquipmentSlotGroup::MainHand);
    }

    /// VarInt-length-prefixed UTF-8 string, matching `read_string`/`MinecraftTypes.writeString`
    /// for the short ASCII strings these tests use (length always < 128, so a single length
    /// byte is correct).
    fn wire_string(s: &str) -> Vec<u8> {
        let mut out = vec![s.len() as u8];
        out.extend_from_slice(s.as_bytes());
        out
    }

    #[test]
    fn test_read_armor_trim_both_registry_ids() {
        // Holder wire format: 0 = custom, N = registry id (N - 1). id=5 -> 6, id=3 -> 4.
        let bytes = vec![6u8, 4u8];
        let mut buf = Bytes::from(bytes.clone());
        let trim = read_armor_trim(&mut buf).expect("parse armor trim");

        match trim.material {
            TrimMaterialHolder::RegistryId(id) => assert_eq!(id, 5),
            TrimMaterialHolder::Custom(_) => panic!("expected registry id material"),
        }
        match trim.pattern {
            crate::packets::clientbound::TrimPatternHolder::RegistryId(id) => assert_eq!(id, 3),
            crate::packets::clientbound::TrimPatternHolder::Custom(_) => {
                panic!("expected registry id pattern")
            }
        }
        // Exactly the two bytes should have been consumed.
        assert_eq!(buf.remaining(), 0);
    }

    #[test]
    fn test_read_armor_trim_custom_material_registry_pattern() {
        let mut bytes = vec![0u8]; // material: custom
        bytes.extend(wire_string("diamond")); // paletteId
        bytes.extend_from_slice(&[8, 0, 0]); // description: an empty string
        bytes.push(1); // pattern: registry id (0)

        let mut buf = Bytes::from(bytes);
        let trim = read_armor_trim(&mut buf).expect("parse armor trim");

        match trim.material {
            TrimMaterialHolder::Custom(material) => {
                assert_eq!(material.palette_id, "diamond");
            }
            TrimMaterialHolder::RegistryId(_) => panic!("expected custom material"),
        }
        match trim.pattern {
            crate::packets::clientbound::TrimPatternHolder::RegistryId(id) => assert_eq!(id, 0),
            crate::packets::clientbound::TrimPatternHolder::Custom(_) => {
                panic!("expected registry id pattern")
            }
        }
        assert_eq!(buf.remaining(), 0);
    }

    #[test]
    fn test_skip_component_value_trim_matches_real_parser_byte_length() {
        // Fully custom material + custom pattern, exercising every branch of both readers, to
        // prove `skip_component_value` (the byte-skipper used on the live packet-parsing
        // path) consumes exactly as many bytes as the real `read_armor_trim` parser - i.e. the
        // skip path can no longer desync from the real one now that it delegates to it.
        let mut bytes = vec![0u8]; // material: custom
        bytes.extend(wire_string("netherite"));
        bytes.extend_from_slice(&[8, 0, 0]); // description: an empty string
        bytes.push(0); // pattern: custom
        bytes.extend(wire_string("minecraft:coast")); // assetId
        bytes.extend_from_slice(&[8, 0, 0]); // description: an empty string
        bytes.push(1); // decal: true
        bytes.extend_from_slice(&[9, 9, 9]); // trailing bytes from a hypothetical next field

        let mut for_parse = Bytes::from(bytes.clone());
        read_armor_trim(&mut for_parse).expect("parse armor trim");
        let parsed_consumed = bytes.len() - for_parse.remaining();

        let mut for_skip = Bytes::from(bytes.clone());
        skip_component_value(&mut for_skip, DataComponentType::Trim as i32).expect("skip trim component");
        let skipped_consumed = bytes.len() - for_skip.remaining();

        assert_eq!(parsed_consumed, skipped_consumed);
        // Both should stop exactly before the trailing marker bytes.
        assert_eq!(for_parse.remaining(), 3);
        assert_eq!(for_skip.remaining(), 3);
    }

    /// VarInt encoding matching `read_varint`'s LEB128-style decode (7 bits per byte, MSB set
    /// on all but the last byte).
    fn wire_varint(mut value: i32) -> Vec<u8> {
        let mut out = Vec::new();
        loop {
            let mut byte = (value as u32 & 0x7F) as u8;
            value = ((value as u32) >> 7) as i32;
            if value != 0 {
                byte |= 0x80;
            }
            out.push(byte);
            if value == 0 {
                break;
            }
        }
        out
    }

    /// The head of a player that the server knows by name only, then of one it knows all about
    #[test]
    fn heads_have_a_profile() {
        let profile = |value: &[u8]| {
            let mut bytes = vec![2, 0, DataComponentType::Profile as u8];
            bytes.extend(value);
            bytes.extend([DataComponentType::MapId as u8, 9]);
            let mut buf = Bytes::from(bytes);
            let components = read_data_component_patch(&mut buf).unwrap();
            assert!(buf.is_empty());
            assert_eq!(components.get_int(DataComponentType::MapId), Some(9));
            components.get_profile().unwrap().clone()
        };
        let by_name = profile(b"\0\x01\x05Notch\0\0\0\0\0\0");
        assert_eq!((by_name.name.as_deref(), by_name.dynamic), (Some("Notch"), true));
        assert_eq!(by_name.uuid, None);

        let mut known = vec![1];
        known.extend([7; 16]);
        known.extend(b"\x05Notch\x01\x08textures\x02ab\x01\x01c\0\0\0\x01\x01");
        let known = profile(&known);
        assert!(!known.dynamic);
        assert_eq!(known.uuid, Some(uuid::Uuid::from_bytes([7; 16])));
        assert_eq!(known.properties[0].value, "ab");
    }

    /// A shulker box with a slot in use, an empty one and another item, followed by a map id.
    #[test]
    fn a_container_has_optional_slots() {
        let mut bytes = Vec::new();
        bytes.extend([2, 0]);
        bytes.extend([DataComponentType::Container as u8, 3]);
        bytes.extend([1, 20, 5, 0, 0]); // item id 20, five of it, no components
        bytes.push(0);
        bytes.extend([1, 21, 1, 1, 0, DataComponentType::Damage as u8, 7]);
        bytes.extend([DataComponentType::MapId as u8, 9]);

        let mut buf = Bytes::from(bytes);
        let components = read_data_component_patch(&mut buf).unwrap();
        assert!(buf.is_empty());
        assert_eq!(components.get_int(DataComponentType::MapId), Some(9));
        let Some(DataComponentValue::Raw(value)) = components.get(DataComponentType::Container)
        else {
            panic!("the container is missing");
        };
        let slots = read_container(Bytes::from(value.clone())).unwrap();
        let slots: Vec<_> =
            slots.iter().map(|slot| slot.as_ref().map(|item| (item.item_id, item.count))).collect();
        assert_eq!(slots, [Some((20, 5)), None, Some((21, 1))]);
    }

    /// End-to-end test of [`read_data_component_patch`] itself (the actual wire-format entry
    /// point every clientbound item-carrying packet reads through via
    /// `read_optional_item_stack` in `packets/clientbound.rs`): a patch mixing a component this
    /// function decodes into a real value (`Damage`), a component it does *not* decode
    /// (`PotionDurationScale` - a float, chosen because it's simple to hand-encode) sitting in between, and another decoded component
    /// (`Trim`) afterward, proving that skipping an undecoded component correctly realigns the
    /// buffer for whatever comes after it - i.e. this function can mix decoded and skipped
    /// components in one patch without desyncing.
    #[test]
    fn test_read_data_component_patch_mixed_decoded_and_skipped_components() {
        let mut bytes = Vec::new();
        bytes.extend(wire_varint(3)); // non-null component count
        bytes.extend(wire_varint(0)); // null component count

        // Component 1: Damage (decoded) = 7
        bytes.extend(wire_varint(DataComponentType::Damage as i32));
        bytes.extend(wire_varint(7));

        // Component 2: PotionDurationScale (NOT decoded - falls through to skip_component_value)
        bytes.extend(wire_varint(DataComponentType::PotionDurationScale as i32));
        bytes.extend(0.25f32.to_be_bytes());

        // Component 3: Trim (decoded) - two registry-id holders, matches
        // test_read_armor_trim_both_registry_ids's encoding (material id 5, pattern id 3).
        bytes.extend(wire_varint(DataComponentType::Trim as i32));
        bytes.extend_from_slice(&[6u8, 4u8]);

        let mut buf = Bytes::from(bytes);
        let components = read_data_component_patch(&mut buf).expect("parse data component patch");

        // All bytes consumed - proves the skip didn't over/under-consume and desync the
        // Trim component that follows it.
        assert_eq!(buf.remaining(), 0, "patch should be fully consumed");

        assert_eq!(components.get_int(DataComponentType::Damage), Some(7));

        // The second one was skipped, not decoded: it must be *present* (so `is_empty()`/`contains()`
        // correctly reflect that the wire patch had a non-null component here, matching Java's
        // `DataComponentsPatch != null` semantics) but not readable through any typed getter.
        assert!(components.contains(DataComponentType::PotionDurationScale));
        assert_eq!(components.get_int(DataComponentType::PotionDurationScale), None);

        let trim = components
            .get_trim()
            .expect("trim should have been decoded");
        match trim.material {
            TrimMaterialHolder::RegistryId(id) => assert_eq!(id, 5),
            TrimMaterialHolder::Custom(_) => panic!("expected registry id material"),
        }
        match trim.pattern {
            crate::packets::clientbound::TrimPatternHolder::RegistryId(id) => assert_eq!(id, 3),
            crate::packets::clientbound::TrimPatternHolder::Custom(_) => {
                panic!("expected registry id pattern")
            }
        }

        assert!(!components.is_empty());
    }

    #[test]
    fn test_read_data_component_patch_empty_patch_is_empty() {
        let mut bytes = Vec::new();
        bytes.extend(wire_varint(0)); // non-null component count
        bytes.extend(wire_varint(0)); // null component count

        let mut buf = Bytes::from(bytes);
        let components = read_data_component_patch(&mut buf).expect("parse empty patch");

        assert!(components.is_empty());
        assert_eq!(buf.remaining(), 0);
    }

    #[test]
    fn test_read_data_component_patch_custom_name_and_lore() {
        // NBT TAG_String "Excalibur" for CustomName, and a one-entry Lore list of the NBT
        // TAG_String "A legendary blade" - both use the same unnamed-NBT text-component format
        // MinecraftTypes.readComponent uses (tag type byte + payload, no name field).
        fn nbt_string(s: &str) -> Vec<u8> {
            let mut out = vec![8u8]; // TAG_String
            out.extend_from_slice(&(s.len() as u16).to_be_bytes());
            out.extend_from_slice(s.as_bytes());
            out
        }

        let mut bytes = Vec::new();
        bytes.extend(wire_varint(2)); // non-null component count
        bytes.extend(wire_varint(0)); // null component count

        bytes.extend(wire_varint(DataComponentType::CustomName as i32));
        bytes.extend(nbt_string("Excalibur"));

        bytes.extend(wire_varint(DataComponentType::Lore as i32));
        bytes.extend(wire_varint(1)); // one lore line
        bytes.extend(nbt_string("A legendary blade"));

        let mut buf = Bytes::from(bytes);
        let components = read_data_component_patch(&mut buf).expect("parse patch");

        assert_eq!(buf.remaining(), 0);
        assert_eq!(
            components.get_text_component(DataComponentType::CustomName),
            Some("\"Excalibur\"")
        );
        match components.get(DataComponentType::Lore) {
            Some(DataComponentValue::StringList(lines)) => {
                assert_eq!(lines, &vec!["\"A legendary blade\"".to_string()]);
            }
            other => panic!("expected Lore StringList, got {other:?}"),
        }
    }

    #[test]
    fn test_read_instrument_holder_registry_id() {
        // Holder wire format: 0 = custom, N = registry id (N - 1). id=7 -> 8.
        let mut buf = Bytes::from(vec![8u8]);
        let holder = read_instrument_holder(&mut buf).expect("parse instrument holder");
        match holder {
            InstrumentHolder::RegistryId(id) => assert_eq!(id, 7),
            InstrumentHolder::Custom(_) => panic!("expected registry id"),
        }
        assert_eq!(buf.remaining(), 0);
    }

    #[test]
    fn test_read_instrument_holder_custom() {
        let mut bytes = vec![0u8]; // holder: custom
        bytes.push(3); // soundEvent: builtin id 2 (wire value id+1)
        bytes.extend_from_slice(&4.0f32.to_be_bytes()); // useDuration
        bytes.extend_from_slice(&16.0f32.to_be_bytes()); // range
        bytes.push(1); // durabilityDamage
        bytes.extend_from_slice(&[8, 0, 0]); // description: an empty string

        let mut buf = Bytes::from(bytes);
        let holder = read_instrument_holder(&mut buf).expect("parse instrument holder");
        match holder {
            InstrumentHolder::Custom(instrument) => {
                assert!(matches!(
                    instrument.sound_event,
                    crate::data::Sound::Builtin(2)
                ));
                assert_eq!(instrument.use_duration, 4.0);
                assert_eq!(instrument.range, 16.0);
                assert_eq!(instrument.durability_damage, 1);
            }
            InstrumentHolder::RegistryId(_) => panic!("expected custom instrument"),
        }
        assert_eq!(buf.remaining(), 0);
    }

    #[test]
    fn test_read_jukebox_song_holder_registry_id() {
        let mut buf = Bytes::from(vec![2u8]); // registry id 1
        let holder = read_jukebox_song_holder(&mut buf).expect("parse jukebox song holder");
        match holder {
            JukeboxSongHolder::RegistryId(id) => assert_eq!(id, 1),
            JukeboxSongHolder::Custom(_) => panic!("expected registry id"),
        }
        assert_eq!(buf.remaining(), 0);
    }

    #[test]
    fn test_read_jukebox_song_holder_custom() {
        let mut bytes = vec![0u8]; // holder: custom
        bytes.push(1); // soundEvent: builtin id 0 (wire value id+1)
        bytes.extend_from_slice(&[8, 0, 0]); // description: an empty string
        bytes.extend_from_slice(&123.5f32.to_be_bytes()); // lengthInSeconds
        bytes.push(15); // comparatorOutput (VarInt)

        let mut buf = Bytes::from(bytes);
        let holder = read_jukebox_song_holder(&mut buf).expect("parse jukebox song holder");
        match holder {
            JukeboxSongHolder::Custom(song) => {
                assert!(matches!(song.sound_event, crate::data::Sound::Builtin(0)));
                assert_eq!(song.length_in_seconds, 123.5);
                assert_eq!(song.comparator_output, 15);
            }
            JukeboxSongHolder::RegistryId(_) => panic!("expected custom song"),
        }
        assert_eq!(buf.remaining(), 0);
    }

    #[test]
    fn test_read_data_component_patch_equippable() {
        let mut bytes = Vec::new();
        bytes.extend(wire_varint(1)); // non-null component count
        bytes.extend(wire_varint(0)); // null component count
        bytes.extend(wire_varint(DataComponentType::Equippable as i32));
        bytes.extend(wire_varint(6)); // BODY slot
        bytes.extend_from_slice(&[1, 1]); // registry sound id 0
        bytes.push(0); // no model
        bytes.push(0); // no camera overlay
        bytes.push(1); // allowedEntities present
        bytes.extend(wire_varint(3)); // two explicit holder IDs
        bytes.extend(wire_varint(78)); // llama
        bytes.extend(wire_varint(135)); // trader llama
        bytes.extend_from_slice(&[1, 1, 1, 0, 1]);
        bytes.extend_from_slice(&[1, 2]); // shearing sound registry id 1

        let mut buf = Bytes::from(bytes);
        let components = read_data_component_patch(&mut buf).expect("parse equippable patch");
        assert_eq!(buf.remaining(), 0);

        let equippable = components
            .get_equippable()
            .expect("equippable should be retained");
        assert_eq!(equippable.slot, EquipmentSlot::Body);
        assert!(!equippable.equip_on_interact);
        assert!(equippable.can_be_sheared);
        assert_eq!(
            equippable.allowed_entities,
            Some(HolderSet::Direct(vec![78, 135]))
        );
    }

    #[test]
    fn test_read_trim_material_holder_registry_id() {
        // Holder wire format: 0 = custom, N = registry id (N - 1). id=5 -> 6.
        let mut buf = Bytes::from(vec![6u8]);
        let holder = read_trim_material_holder(&mut buf).expect("parse trim material holder");
        match holder {
            TrimMaterialHolder::RegistryId(id) => assert_eq!(id, 5),
            TrimMaterialHolder::Custom(_) => panic!("expected registry id"),
        }
        assert_eq!(buf.remaining(), 0);
    }

    /// End-to-end test of [`read_data_component_patch`] decoding a real `Holder<Instrument>`
    /// value for the `Instrument` component.
    #[test]
    fn test_read_data_component_patch_instrument_registry_id() {
        let mut bytes = Vec::new();
        bytes.extend(wire_varint(1)); // non-null component count
        bytes.extend(wire_varint(0)); // null component count

        bytes.extend(wire_varint(DataComponentType::Instrument as i32));
        bytes.push(8); // Holder<Instrument>: registry id 7

        let mut buf = Bytes::from(bytes);
        let components = read_data_component_patch(&mut buf).expect("parse patch");
        assert_eq!(buf.remaining(), 0);

        match components
            .get_instrument()
            .expect("instrument should be decoded")
        {
            InstrumentHolder::RegistryId(id) => assert_eq!(*id, 7),
            InstrumentHolder::Custom(_) => panic!("expected registry id instrument"),
        }
    }

    /// Same as above but for a fully inline (`custom`) `Holder<Instrument>`, exercising the
    /// sound/useDuration/range/description fields.
    #[test]
    fn test_read_data_component_patch_instrument_custom() {
        let mut bytes = Vec::new();
        bytes.extend(wire_varint(1));
        bytes.extend(wire_varint(0));

        bytes.extend(wire_varint(DataComponentType::Instrument as i32));
        bytes.push(0); // Holder<Instrument>: custom
        bytes.push(5); // soundEvent: builtin id 4 (wire value id+1)
        bytes.extend_from_slice(&8.0f32.to_be_bytes()); // useDuration
        bytes.extend_from_slice(&32.0f32.to_be_bytes()); // range
        bytes.push(1); // durabilityDamage
        bytes.extend_from_slice(&[8, 0, 0]); // description: an empty string

        let mut buf = Bytes::from(bytes);
        let components = read_data_component_patch(&mut buf).expect("parse patch");
        assert_eq!(buf.remaining(), 0);

        match components
            .get_instrument()
            .expect("instrument should be decoded")
        {
            InstrumentHolder::Custom(instrument) => {
                assert!(matches!(
                    instrument.sound_event,
                    crate::data::Sound::Builtin(4)
                ));
                assert_eq!(instrument.range, 32.0);
            }
            InstrumentHolder::RegistryId(_) => panic!("expected custom instrument"),
        }
    }

    /// End-to-end test of [`read_data_component_patch`] decoding a real
    /// `Holder<ArmorTrim.TrimMaterial>` value for the `ProvidesTrimMaterial` component.
    #[test]
    fn test_read_data_component_patch_provides_trim_material_registry_id() {
        let mut bytes = Vec::new();
        bytes.extend(wire_varint(1));
        bytes.extend(wire_varint(0));

        bytes.extend(wire_varint(DataComponentType::ProvidesTrimMaterial as i32));
        bytes.push(6); // Holder<TrimMaterial>: registry id 5

        let mut buf = Bytes::from(bytes);
        let components = read_data_component_patch(&mut buf).expect("parse patch");
        assert_eq!(buf.remaining(), 0);

        match components
            .get_provides_trim_material()
            .expect("provides_trim_material should be decoded")
        {
            TrimMaterialHolder::RegistryId(id) => assert_eq!(*id, 5),
            TrimMaterialHolder::Custom(_) => panic!("expected registry id material"),
        }
    }

    /// Same as above but for a fully inline (`custom`) `Holder<ArmorTrim.TrimMaterial>`.
    #[test]
    fn test_read_data_component_patch_provides_trim_material_custom() {
        let mut bytes = Vec::new();
        bytes.extend(wire_varint(1));
        bytes.extend(wire_varint(0));

        bytes.extend(wire_varint(DataComponentType::ProvidesTrimMaterial as i32));
        bytes.push(0); // Holder<TrimMaterial>: custom
        bytes.extend(wire_string("modded_alloy")); // paletteId
        bytes.extend_from_slice(&[8, 0, 0]); // description: an empty string

        let mut buf = Bytes::from(bytes);
        let components = read_data_component_patch(&mut buf).expect("parse patch");
        assert_eq!(buf.remaining(), 0);

        match components
            .get_provides_trim_material()
            .expect("provides_trim_material should be decoded")
        {
            TrimMaterialHolder::Custom(material) => {
                assert_eq!(material.palette_id, "modded_alloy");
            }
            TrimMaterialHolder::RegistryId(_) => panic!("expected custom material"),
        }
    }

    /// Proves `skip_component_value` (the byte-skipper on the live packet-parsing path)
    /// consumes exactly as many bytes as [`read_instrument_holder`], for both branches.
    #[test]
    fn test_skip_component_value_instrument_matches_real_parser_byte_length() {
        let mut bytes = vec![0u8]; // custom
        bytes.push(5); // soundEvent: builtin id 4
        bytes.extend_from_slice(&8.0f32.to_be_bytes());
        bytes.extend_from_slice(&32.0f32.to_be_bytes());
        bytes.push(1); // durabilityDamage
        bytes.extend_from_slice(&[8, 0, 0]); // description: an empty string
        bytes.extend_from_slice(&[9, 9, 9]); // trailing marker

        let mut for_parse = Bytes::from(bytes.clone());
        read_instrument_holder(&mut for_parse).expect("parse instrument holder");

        let mut for_skip = Bytes::from(bytes.clone());
        skip_component_value(&mut for_skip, DataComponentType::Instrument as i32).expect("skip instrument component");

        assert_eq!(for_parse.remaining(), for_skip.remaining());
        assert_eq!(for_parse.remaining(), 3);
    }

    /// Proves `skip_component_value` (the byte-skipper on the live packet-parsing path,
    /// previously wrongly implemented as `skip_resource_location`) now consumes exactly as many
    /// bytes as [`read_trim_material_holder`], for both branches.
    #[test]
    fn test_skip_component_value_provides_trim_material_matches_real_parser_byte_length() {
        let mut bytes = vec![0u8]; // custom
        bytes.extend(wire_string("modded_alloy"));
        bytes.extend_from_slice(&[8, 0, 0]); // description: an empty string
        bytes.extend_from_slice(&[9, 9, 9]); // trailing marker

        let mut for_parse = Bytes::from(bytes.clone());
        read_trim_material_holder(&mut for_parse).expect("parse trim material holder");

        let mut for_skip = Bytes::from(bytes.clone());
        skip_component_value(&mut for_skip, DataComponentType::ProvidesTrimMaterial as i32).expect("skip provides_trim_material component");

        assert_eq!(for_parse.remaining(), for_skip.remaining());
        assert_eq!(for_parse.remaining(), 3);
    }

    #[test]
    fn test_read_data_component_patch_tooltip_display() {
        let mut bytes = Vec::new();
        bytes.extend(wire_varint(1)); // one non-null component
        bytes.extend(wire_varint(0)); // no removals
        bytes.extend(wire_varint(DataComponentType::TooltipDisplay as i32));
        bytes.extend_from_slice(&[1, 0]); // splitLines, hideTooltip
        bytes.extend(wire_varint(2));
        bytes.extend(wire_varint(DataComponentType::Lore as i32));
        bytes.extend(wire_varint(DataComponentType::Unbreakable as i32));

        let mut buf = Bytes::from(bytes);
        let components = read_data_component_patch(&mut buf).expect("parse tooltip display");
        assert_eq!(buf.remaining(), 0);
        assert_eq!(
            components.get_tooltip_display(),
            Some(&TooltipDisplay {
                hide_tooltip: false,
                split_lines: true,
                hidden_components: vec![DataComponentType::Lore, DataComponentType::Unbreakable,],
            })
        );
    }

    #[test]
    fn test_read_data_component_patch_tool_with_rules() {
        let mut bytes = Vec::new();
        bytes.extend(wire_varint(1)); // one non-null component
        bytes.extend(wire_varint(0)); // no removals
        bytes.extend(wire_varint(DataComponentType::Tool as i32));

        bytes.extend(wire_varint(2)); // 2 rules
        // Rule 1: explicit block IDs [5, 6], speed 4.0, correctForDrops = true
        bytes.extend(wire_varint(3)); // holder set: 2 holders + 1
        bytes.extend(wire_varint(5));
        bytes.extend(wire_varint(6));
        bytes.push(1); // has speed
        bytes.extend_from_slice(&4.0f32.to_be_bytes());
        bytes.push(1); // has correctForDrops
        bytes.push(1); // true
        // Rule 2: tag reference, no speed, no correctForDrops
        bytes.extend(wire_varint(0)); // holder set: tag
        bytes.extend(wire_string("minecraft:mineable/pickaxe"));
        bytes.push(0); // no speed
        bytes.push(0); // no correctForDrops

        bytes.extend_from_slice(&1.5f32.to_be_bytes()); // defaultMiningSpeed
        bytes.extend(wire_varint(2)); // damagePerBlock
        bytes.push(1); // canDestroyBlocksInCreative = true

        let mut buf = Bytes::from(bytes);
        let components = read_data_component_patch(&mut buf).expect("parse tool component");
        assert_eq!(buf.remaining(), 0);

        let tool = match components.get(DataComponentType::Tool) {
            Some(DataComponentValue::Tool(tool)) => tool,
            other => panic!("expected Tool component, got {other:?}"),
        };
        assert_eq!(tool.rules.len(), 2);
        assert_eq!(tool.rules[0].blocks, HolderSet::Direct(vec![5, 6]));
        assert_eq!(tool.rules[0].speed, Some(4.0));
        assert_eq!(tool.rules[0].correct_for_drops, Some(true));
        assert_eq!(tool.rules[1].blocks, HolderSet::Tag("minecraft:mineable/pickaxe".to_string()));
        assert_eq!(tool.rules[1].speed, None);
        assert_eq!(tool.rules[1].correct_for_drops, None);
        assert_eq!(tool.default_mining_speed, 1.5);
        assert_eq!(tool.damage_per_block, 2);
        assert!(tool.can_destroy_blocks_in_creative);
    }

    #[test]
    fn test_read_data_component_patch_can_break_predicate() {
        let mut bytes = Vec::new();
        bytes.extend(wire_varint(1)); // one non-null component
        bytes.extend(wire_varint(0)); // no removals
        bytes.extend(wire_varint(DataComponentType::CanBreak as i32));

        bytes.extend(wire_varint(1)); // 1 predicate
        bytes.push(1); // has blocks
        bytes.extend(wire_varint(2)); // 1 holder + 1
        bytes.extend(wire_varint(42));
        bytes.push(0); // no properties
        bytes.push(0); // no nbt
        // DataComponentMatchers: exact (0 count) + partial (0 count)
        bytes.extend(wire_varint(0));
        bytes.extend(wire_varint(0));

        let mut buf = Bytes::from(bytes);
        let components = read_data_component_patch(&mut buf).expect("parse can_break component");
        assert_eq!(buf.remaining(), 0);

        let predicate = match components.get(DataComponentType::CanBreak) {
            Some(DataComponentValue::AdventureModePredicate(p)) => p,
            other => panic!("expected AdventureModePredicate component, got {other:?}"),
        };
        assert_eq!(predicate.predicates.len(), 1);
        assert_eq!(predicate.predicates[0].blocks, Some(HolderSet::Direct(vec![42])));
        assert_eq!(predicate.predicates[0].properties, None);
    }

    #[test]
    fn test_read_data_component_patch_preserves_item_model_and_custom_model_data() {
        let mut bytes = Vec::new();
        bytes.extend(wire_varint(2)); // two non-null components
        bytes.extend(wire_varint(0)); // no removals
        bytes.extend(wire_varint(DataComponentType::ItemModel as i32));
        bytes.extend(wire_string("example:wand"));
        bytes.extend(wire_varint(DataComponentType::CustomModelData as i32));
        bytes.extend(wire_varint(2));
        bytes.extend_from_slice(&2.0f32.to_be_bytes());
        bytes.extend_from_slice(&4.0f32.to_be_bytes());
        bytes.extend(wire_varint(2));
        bytes.extend_from_slice(&[1, 0]);
        bytes.extend(wire_varint(1));
        bytes.extend(wire_string("selected"));
        bytes.extend(wire_varint(1));
        bytes.extend_from_slice(&(0xff00ff00u32 as i32).to_be_bytes());

        let mut buf = Bytes::from(bytes);
        let components = read_data_component_patch(&mut buf).expect("parse custom item patch");
        assert_eq!(buf.remaining(), 0);
        assert_eq!(components.get_string(DataComponentType::ItemModel), Some("example:wand"));
        assert_eq!(
            components.get_custom_model_data(),
            Some(&CustomModelData {
                floats: vec![2.0, 4.0],
                bools: vec![true, false],
                strings: vec!["selected".to_string()],
                colors: vec![0xff00ff00u32 as i32],
            })
        );
    }

    #[test]
    fn test_read_data_component_patch_decodes_custom_item_weapon_defaults() {
        let mut bytes = Vec::new();
        bytes.extend(wire_varint(4)); // non-null components
        bytes.extend(wire_varint(0)); // removals
        bytes.extend(wire_varint(DataComponentType::Repairable as i32));
        bytes.extend(wire_varint(2));
        bytes.extend(wire_varint(99));
        bytes.extend(wire_varint(DataComponentType::PiercingWeapon as i32));
        bytes.extend_from_slice(&[1, 0, 0, 0]);
        bytes.extend(wire_varint(DataComponentType::KineticWeapon as i32));
        bytes.extend(wire_varint(2)); // contact cooldown
        bytes.extend(wire_varint(3)); // delay
        bytes.push(1); // dismount condition present
        bytes.extend(wire_varint(4));
        bytes.extend_from_slice(&1.5f32.to_be_bytes());
        bytes.extend_from_slice(&2.5f32.to_be_bytes());
        bytes.extend_from_slice(&[0, 0]); // no knockback/damage conditions
        bytes.extend_from_slice(&0.0f32.to_be_bytes());
        bytes.extend_from_slice(&1.0f32.to_be_bytes());
        bytes.extend_from_slice(&[0, 0]); // no sounds
        bytes.extend(wire_varint(DataComponentType::AttackAnimation as i32));
        bytes.extend(wire_varint(1)); // type
        bytes.extend(wire_varint(8)); // duration

        let mut buf = Bytes::from(bytes);
        let components = read_data_component_patch(&mut buf).expect("parse weapon defaults");
        assert_eq!(buf.remaining(), 0);
        assert!(matches!(components.get(DataComponentType::Repairable), Some(DataComponentValue::Repairable(HolderSet::Direct(ids))) if ids == &vec![99]));
        assert!(matches!(components.get(DataComponentType::PiercingWeapon), Some(DataComponentValue::Unit)));
        assert!(matches!(components.get(DataComponentType::KineticWeapon), Some(DataComponentValue::KineticWeapon(KineticWeapon { delay_ticks: 3, dismount_conditions: Some(condition) })) if condition.max_duration_ticks == 4 && condition.min_speed == 1.5 && condition.min_relative_speed == 2.5));
        assert!(matches!(components.get(DataComponentType::AttackAnimation), Some(DataComponentValue::SwingAnimation(SwingAnimation { animation_type: SwingAnimationType::Whack, duration: 8 }))));
    }
}

#[cfg(test)]
mod write_tests {
    use super::*;

    #[test]
    fn components_of_the_server_go_back_unchanged() {
        // A potion effect isn't decoded, and neither is the text of the custom name of a potion
        let mut wire = BytesMut::new();
        write_varint(&mut wire, 2);
        write_varint(&mut wire, 1);
        write_varint(&mut wire, DataComponentType::Damage as i32);
        write_varint(&mut wire, 300);
        write_varint(&mut wire, DataComponentType::PotionContents as i32);
        wire.put_slice(&[1, 4, 0, 0, 1]);
        write_string(&mut wire, "name");
        write_varint(&mut wire, DataComponentType::Rarity as i32);

        let patch = read_data_component_patch(&mut wire.clone().freeze()).unwrap();
        let mut written = BytesMut::new();
        write_data_component_patch(&mut written, &patch, false);
        assert_eq!(written, wire);
    }

    #[test]
    fn changed_components_are_written_anew() {
        let mut patch = DataComponents::new();
        patch.put(DataComponentType::DyedColor, DataComponentValue::Int(0x0102_0304));
        patch.put(
            DataComponentType::StoredEnchantments,
            DataComponentValue::Enchantments(ItemEnchantments {
                enchantments: vec![Enchantment { id: 7, level: 2 }],
                show_in_tooltip: true,
            }),
        );
        patch.put(DataComponentType::PotionContents, DataComponentValue::PotionContents(PotionContents::new(3)));
        patch.put(DataComponentType::Instrument, DataComponentValue::Instrument(InstrumentHolder::RegistryId(0)));
        patch.put(
            DataComponentType::ItemName,
            DataComponentValue::TextComponent(r#"{"translate":"a"}"#.to_string()),
        );
        patch.put(
            DataComponentType::BundleContents,
            DataComponentValue::ItemStackList(vec![ItemStackTemplate {
                item_id: 5,
                count: 6,
                data_components: DataComponents::new(),
            }]),
        );
        let mut written = BytesMut::new();
        write_data_component_patch(&mut written, &patch, false);
        let mut written = written.freeze();
        assert_eq!(read_data_component_patch(&mut written).unwrap(), patch);
        assert!(written.is_empty());
    }

    #[test]
    fn untrusted_components_have_their_length_in_front() {
        let mut patch = DataComponents::new();
        patch.put(DataComponentType::Damage, DataComponentValue::Int(300));
        let mut written = BytesMut::new();
        write_data_component_patch(&mut written, &patch, true);
        assert_eq!(&written[..], &[1, 0, 3, 2, 0xAC, 0x02]);
        assert_eq!(read_untrusted_component_patch(&mut written.freeze()).unwrap(), patch);
    }
}
