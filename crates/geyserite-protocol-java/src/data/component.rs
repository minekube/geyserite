//! Data components for Java Edition items
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/data/game/item/component/DataComponentTypes.java
//! Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/data/game/item/component/DataComponentTypes.java
//!
//! Data components represent the various properties that can be attached to items.
//! This includes custom names, damage, enchantments, book contents, and many other
//! item-specific data. How they are read and written is in [`super::component_codec`].

use bytes::{Buf, BufMut, Bytes, BytesMut, TryGetError};
use std::collections::{BTreeMap, HashMap};

use crate::data::{Effect, Sound};
use crate::interner::Interned;
use crate::packet;

macro_rules! component_types {
    ($($name:ident = $key:literal,)*) => {
        /// The types in the order that they are registered in, which gives them their network ID.
        ///
        /// A component patch doesn't say how long its values are. A single wrong ID corrupts
        /// everything that comes after it.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        #[repr(i32)]
        pub enum DataComponentType {
            $($name,)*
        }

        impl DataComponentType {
            pub const VALUES: &'static [Self] = &[$(Self::$name,)*];

            /// The key of the type, e.g. `minecraft:custom_data`
            pub fn key(self) -> &'static str {
                match self {
                    $(Self::$name => concat!("minecraft:", $key),)*
                }
            }
        }
    };
}

component_types! {
    CustomData = "custom_data",
    MaxStackSize = "max_stack_size",
    MaxDamage = "max_damage",
    Damage = "damage",
    Unbreakable = "unbreakable",
    UseEffects = "use_effects",
    CustomName = "custom_name",
    MinimumAttackCharge = "minimum_attack_charge",
    DamageType = "damage_type",
    ItemName = "item_name",
    ItemModel = "item_model",
    Lore = "lore",
    Rarity = "rarity",
    Enchantments = "enchantments",
    CanPlaceOn = "can_place_on",
    CanBreak = "can_break",
    AttributeModifiers = "attribute_modifiers",
    CustomModelData = "custom_model_data",
    TooltipDisplay = "tooltip_display",
    RepairCost = "repair_cost",
    CreativeSlotLock = "creative_slot_lock",
    EnchantmentGlintOverride = "enchantment_glint_override",
    IntangibleProjectile = "intangible_projectile",
    Food = "food",
    Consumable = "consumable",
    UseRemainder = "use_remainder",
    UseCooldown = "use_cooldown",
    DamageResistant = "damage_resistant",
    Tool = "tool",
    Weapon = "weapon",
    AttackRange = "attack_range",
    Enchantable = "enchantable",
    Equippable = "equippable",
    Repairable = "repairable",
    Glider = "glider",
    TooltipStyle = "tooltip_style",
    DeathProtection = "death_protection",
    BlocksAttacks = "blocks_attacks",
    PiercingWeapon = "piercing_weapon",
    KineticWeapon = "kinetic_weapon",
    AttackAnimation = "attack_animation",
    InteractAnimation = "interact_animation",
    AdditionalTradeCost = "additional_trade_cost",
    BlockTransformer = "block_transformer",
    VillagerFood = "villager_food",
    DispenseBehavior = "dispense_behavior",
    StoredEnchantments = "stored_enchantments",
    Dye = "dye",
    DyedColor = "dyed_color",
    MapId = "map_id",
    MapDecorations = "map_decorations",
    MapPostProcessing = "map_post_processing",
    ChargedProjectiles = "charged_projectiles",
    BundleContents = "bundle_contents",
    PotionContents = "potion_contents",
    PotionDurationScale = "potion_duration_scale",
    SuspiciousStewEffects = "suspicious_stew_effects",
    WritableBookContent = "writable_book_content",
    WrittenBookContent = "written_book_content",
    Trim = "trim",
    DebugStickState = "debug_stick_state",
    EntityData = "entity_data",
    BucketEntityData = "bucket_entity_data",
    BlockEntityData = "block_entity_data",
    Instrument = "instrument",
    ProvidesTrimMaterial = "provides_trim_material",
    OminousBottleAmplifier = "ominous_bottle_amplifier",
    JukeboxPlayable = "jukebox_playable",
    ProvidesBannerPatterns = "provides_banner_patterns",
    Recipes = "recipes",
    LodestoneTracker = "lodestone_tracker",
    FireworkExplosion = "firework_explosion",
    Fireworks = "fireworks",
    Profile = "profile",
    NoteBlockSound = "note_block_sound",
    BannerPatterns = "banner_patterns",
    BaseColor = "base_color",
    PotDecorations = "pot_decorations",
    Container = "container",
    BlockState = "block_state",
    Bees = "bees",
    SulfurCubeContent = "sulfur_cube_content",
    Lock = "lock",
    ContainerLoot = "container_loot",
    BreakSound = "break_sound",
    Compostable = "compostable",
    CookingFuel = "cooking_fuel",
    BrewingFuel = "brewing_fuel",
    MobVisibility = "mob_visibility",
    VillagerVariant = "villager/variant",
    WolfVariant = "wolf/variant",
    WolfSoundVariant = "wolf/sound_variant",
    WolfCollar = "wolf/collar",
    FoxVariant = "fox/variant",
    SalmonSize = "salmon/size",
    ParrotVariant = "parrot/variant",
    TropicalFishPattern = "tropical_fish/pattern",
    TropicalFishBaseColor = "tropical_fish/base_color",
    TropicalFishPatternColor = "tropical_fish/pattern_color",
    MooshroomVariant = "mooshroom/variant",
    RabbitVariant = "rabbit/variant",
    PigVariant = "pig/variant",
    PigSoundVariant = "pig/sound_variant",
    CowVariant = "cow/variant",
    CowSoundVariant = "cow/sound_variant",
    ChickenVariant = "chicken/variant",
    ChickenSoundVariant = "chicken/sound_variant",
    ZombieNautilusVariant = "zombie_nautilus/variant",
    FrogVariant = "frog/variant",
    HorseVariant = "horse/variant",
    PaintingVariant = "painting/variant",
    LlamaVariant = "llama/variant",
    AxolotlVariant = "axolotl/variant",
    CatVariant = "cat/variant",
    CatSoundVariant = "cat/sound_variant",
    CatCollar = "cat/collar",
    SheepColor = "sheep/color",
    ShulkerColor = "shulker/color",
    ProvidesPotteryPattern = "provides_pottery_pattern",
    SignTextFront = "sign_text_front",
    SignTextBack = "sign_text_back",
    Waxed = "waxed",
    CushionColor = "cushion/color",
}

impl DataComponentType {
    /// Get the component type from its key. The namespace may be missing if it's `minecraft`.
    ///
    /// Ported from: `DataComponentTypes.fromKey`
    pub fn from_key(key: &str) -> Option<Self> {
        let key = key.strip_prefix("minecraft:").unwrap_or(key);
        Self::VALUES.iter().copied().find(|component| component.key()["minecraft:".len()..] == *key)
    }

    /// Get the component type from its numeric ID
    pub fn from_id(id: i32) -> Option<Self> {
        Self::VALUES.get(usize::try_from(id).ok()?).copied()
    }
}

/// A collection of data components attached to an item
///
/// Copies share the list until one of them is changed.
#[derive(Clone, Default)]
pub struct DataComponents {
    /// Sorted by the type, and `None` if there is nothing in it.
    ///
    /// The value is `None` for a type that was explicitly removed by a `DataComponentsPatch`, as
    /// Java has it as a `null` in the patch map. That is something else than not being in here:
    /// absent means "inherit the item's defaults", while removed means "do not inherit this
    /// default".
    pub(super) entries: Option<Interned<Vec<Entry>>>,
}

pub(super) type Entry = (DataComponentType, Option<DataComponentValue>);

impl PartialEq for DataComponents {
    fn eq(&self, other: &Self) -> bool {
        match (&self.entries, &other.entries) {
            (Some(own), Some(others)) if Interned::ptr_eq(own, others) => true,
            _ => self.entries() == other.entries(),
        }
    }
}

impl std::fmt::Debug for DataComponents {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_map().entries(self.entries().iter().map(|(component_type, value)| (component_type, value))).finish()
    }
}

/// Value that can be stored in a data component
///
/// There are a lot of these, so what is larger than a list is boxed.
#[derive(Debug, Clone, PartialEq)]
pub enum DataComponentValue {
    /// Marker component with no data
    Unit,
    /// A number, often the ID of something in a registry or an enum
    Int(i32),
    Float(f32),
    Bool(bool),
    /// The key of something
    String(String),
    /// Text component (JSON)
    TextComponent(String),
    /// Text components (JSON), the lines of the lore
    StringList(Vec<String>),
    PotDecorations(Box<PotDecorations>),
    /// Data that Java keeps as NBT
    Nbt(RawNbt),
    Sound(Box<Sound>),
    HolderSet(HolderSet),
    ItemStack(Box<ItemStackTemplate>),
    /// Java's item-stack-template lists, used by `charged_projectiles` and
    /// `bundle_contents`. These must retain the item IDs, counts, and patches: custom item
    /// predicates inspect both projectile kind/count and the exact bundle fullness.
    ItemStackList(Vec<ItemStackTemplate>),
    /// The slots of a container, which may be empty
    Container(Vec<Option<ItemStackTemplate>>),
    /// Java's `minecraft:custom_model_data` lists used by resource-pack and
    /// custom-item predicates.
    CustomModelData(Box<CustomModelData>),
    /// Controls whether the whole item tooltip, or individual component-derived sections, are
    /// visible to the player.
    TooltipDisplay(Box<TooltipDisplay>),
    UseCooldown(Box<UseCooldown>),
    UseEffects(UseEffects),
    Food(FoodProperties),
    Consumable(Box<Consumable>),
    /// The effects of `death_protection`
    ConsumeEffects(Vec<ConsumeEffect>),
    Tool(Box<ToolData>),
    Weapon(Weapon),
    AdventureModePredicate(AdventureModePredicate),
    AttackRange(AttackRange),
    PiercingWeapon(Box<PiercingWeapon>),
    KineticWeapon(Box<KineticWeapon>),
    SwingAnimation(SwingAnimation),
    BlocksAttacks(Box<BlocksAttacks>),
    Enchantments(ItemEnchantments),
    /// Per-stack Java attribute modifiers. These remain distinct from gathered base components:
    /// Geyser only creates modifier lore for this patch value.
    AttributeModifiers(ItemAttributeModifiers),
    WritableBookContent(WritableBookContent),
    WrittenBookContent(Box<WrittenBookContent>),
    Profile(Box<ResolvableProfile>),
    Equippable(Box<Equippable>),
    Trim(Box<ArmorTrim>),
    PotionContents(Box<PotionContents>),
    SuspiciousStewEffects(Vec<SuspiciousStewEffect>),
    Instrument(Box<InstrumentHolder>),
    /// Declares which trim material an item, e.g. an ingot, provides
    ProvidesTrimMaterial(Box<TrimMaterialHolder>),
    JukeboxPlayable(Box<JukeboxSongHolder>),
    TypedEntityData(Box<TypedEntityData>),
    LodestoneTracker(Box<LodestoneTracker>),
    FireworkExplosion(Box<FireworkExplosion>),
    Fireworks(Box<Fireworks>),
    BannerPatterns(Vec<BannerPatternLayer>),
    /// The properties of the block an item places
    BlockState(BTreeMap<String, String>),
    Bees(Vec<BeehiveOccupant>),
    PaintingVariant(Box<PaintingVariantHolder>),
    Compostable(Resolvable<i32>),
    CookingFuel(Box<CookingFuel>),
    BrewingFuel(Box<BrewingFuel>),
    MobVisibility(Box<MobVisibility>),
    SignText(Box<SignText>),
}

/// A `Holder` of MCProtocolLib: the ID of a registry entry, or the data of one that isn't in it
///
/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/Holder.java
#[derive(Debug, Clone, PartialEq)]
pub enum Holder<T> {
    RegistryId(i32),
    Custom(T),
}

impl<T> Holder<T> {
    /// The ID, if it's not a custom one
    pub fn id(&self) -> Option<i32> {
        match self {
            Self::RegistryId(id) => Some(*id),
            Self::Custom(_) => None,
        }
    }
}

pub type TrimMaterialHolder = Holder<TrimMaterial>;
pub type TrimPatternHolder = Holder<TrimPattern>;
pub type InstrumentHolder = Holder<Instrument>;
pub type JukeboxSongHolder = Holder<JukeboxSong>;
pub type PaintingVariantHolder = Holder<PaintingVariant>;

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
/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/item/component/TooltipDisplay.java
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

#[derive(Debug, Clone, PartialEq)]
pub struct UseEffects {
    pub can_sprint: bool,
    pub interact_vibrations: bool,
    pub speed_multiplier: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FoodProperties {
    pub nutrition: i32,
    pub saturation: f32,
    pub can_always_eat: bool,
}

/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/item/component/Consumable.java
#[derive(Debug, Clone, PartialEq)]
pub struct Consumable {
    pub consume_seconds: f32,
    /// Ordinal of `ItemUseAnimation`
    pub animation: i32,
    pub sound: Option<Sound>,
    pub has_consume_particles: bool,
    pub on_consume_effects: Vec<ConsumeEffect>,
}

/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/item/component/ConsumeEffect.java
#[derive(Debug, Clone, PartialEq)]
pub enum ConsumeEffect {
    ApplyEffects { effects: Vec<MobEffectInstance>, probability: f32 },
    RemoveEffects(HolderSet),
    ClearAllEffects,
    TeleportRandomly { diameter: f32, directional_particles: bool },
    PlaySound(Sound),
}

/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/item/component/MobEffectInstance.java
#[derive(Debug, Clone, PartialEq)]
pub struct MobEffectInstance {
    pub effect: Effect,
    pub details: MobEffectDetails,
}

/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/item/component/MobEffectDetails.java
#[derive(Debug, Clone, PartialEq)]
pub struct MobEffectDetails {
    pub amplifier: i32,
    pub duration: i32,
    pub ambient: bool,
    pub show_particles: bool,
    pub show_icon: bool,
    /// The weaker effect that comes back when this one is over
    pub hidden_effect: Option<Box<MobEffectDetails>>,
}

/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/item/component/SuspiciousStewEffect.java
#[derive(Debug, Clone, PartialEq)]
pub struct SuspiciousStewEffect {
    pub mob_effect_id: i32,
    pub duration: i32,
}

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

/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/item/component/Weapon.java
#[derive(Debug, Clone, PartialEq)]
pub struct Weapon {
    pub item_damage_per_attack: i32,
    pub disable_blocking_for_seconds: f32,
}

/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/item/component/AttackRange.java
#[derive(Debug, Clone, PartialEq)]
pub struct AttackRange {
    pub min_reach: f32,
    pub max_reach: f32,
    pub min_creative_reach: f32,
    pub max_creative_reach: f32,
    pub hitbox_margin: f32,
    pub mob_factor: f32,
}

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
#[derive(Debug, Clone, PartialEq)]
pub struct BlockPredicate {
    pub blocks: Option<HolderSet>,
    pub properties: Option<Vec<PropertyMatcher>>,
    pub nbt: Option<RawNbt>,
    pub components: DataComponentMatchers,
}

/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/item/component/DataComponentMatchers.java
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DataComponentMatchers {
    pub exact: DataComponents,
    pub partial: Vec<PartialComponentMatcher>,
}

/// An entry of `DataComponentMatchers.partialMatchers`
#[derive(Debug, Clone, PartialEq)]
pub struct PartialComponentMatcher {
    pub is_predicate: bool,
    pub id: i32,
    pub value: RawNbt,
}

/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/item/component/AdventureModePredicate.java
#[derive(Debug, Clone, PartialEq)]
pub struct AdventureModePredicate {
    pub predicates: Vec<BlockPredicate>,
}

/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/item/component/PiercingWeapon.java
#[derive(Debug, Clone, PartialEq)]
pub struct PiercingWeapon {
    pub deals_knockback: bool,
    pub dismounts: bool,
    pub sound: Option<Sound>,
    pub hit_sound: Option<Sound>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct KineticWeaponCondition {
    pub max_duration_ticks: i32,
    pub min_speed: f32,
    pub min_relative_speed: f32,
}

/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/item/component/KineticWeapon.java
#[derive(Debug, Clone, PartialEq)]
pub struct KineticWeapon {
    pub contact_cooldown_ticks: i32,
    pub delay_ticks: i32,
    pub dismount_conditions: Option<KineticWeaponCondition>,
    pub knockback_conditions: Option<KineticWeaponCondition>,
    pub damage_conditions: Option<KineticWeaponCondition>,
    pub forward_movement: f32,
    pub damage_multiplier: f32,
    pub sound: Option<Sound>,
    pub hit_sound: Option<Sound>,
}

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

/// A number, or the key of what provides it on the server
///
/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/item/component/ResolvableInt.java
/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/item/component/ResolvableFloat.java
#[derive(Debug, Clone, PartialEq)]
pub enum Resolvable<T> {
    Constant(T),
    Key(String),
}

/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/item/component/CookingFuel.java
#[derive(Debug, Clone, PartialEq)]
pub struct CookingFuel {
    pub burn_time: Resolvable<i32>,
    pub speed_multiplier: Resolvable<f32>,
}

/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/item/component/BrewingFuel.java
#[derive(Debug, Clone, PartialEq)]
pub struct BrewingFuel {
    pub uses: Resolvable<i32>,
    pub speed_multiplier: Resolvable<f32>,
}

/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/item/component/MobVisibility.java
#[derive(Debug, Clone, PartialEq)]
pub struct MobVisibility {
    pub targeting_entity_types: HolderSet,
    pub visibility: f32,
}

/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/item/component/SignText.java
#[derive(Debug, Clone, PartialEq)]
pub struct SignText {
    /// Text components (JSON)
    pub messages: [String; 4],
    /// Text components (JSON)
    pub filtered_messages: Option<[String; 4]>,
    pub color: i32,
    pub has_glowing_text: bool,
}

/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/item/component/BlocksAttacks.java
#[derive(Debug, Clone, PartialEq)]
pub struct BlocksAttacks {
    pub block_delay_seconds: f32,
    pub disable_cooldown_scale: f32,
    pub damage_reductions: Vec<DamageReduction>,
    pub item_damage: ItemDamageFunction,
    pub bypassed_by: Option<HolderSet>,
    pub block_sound: Option<Sound>,
    pub disable_sound: Option<Sound>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DamageReduction {
    pub horizontal_blocking_angle: f32,
    pub damage_type: Option<HolderSet>,
    pub base: f32,
    pub factor: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ItemDamageFunction {
    pub threshold: f32,
    pub base: f32,
    pub factor: f32,
}

/// Enchantments on an item, ordered by their ID as Java has them in a map
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ItemEnchantments {
    pub enchantments: Vec<Enchantment>,
}

/// Ported from MCProtocolLib's `ItemAttributeModifiers`.
#[derive(Debug, Clone, PartialEq)]
pub struct ItemAttributeModifiers {
    pub modifiers: Vec<ItemAttributeModifierEntry>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ItemAttributeModifierEntry {
    pub attribute: i32,
    pub id: String,
    pub amount: f64,
    pub operation: AttributeModifierOperation,
    pub slot: EquipmentSlotGroup,
    pub display: AttributeModifierDisplay,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttributeModifierOperation {
    Add,
    AddMultipliedBase,
    AddMultipliedTotal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EquipmentSlotGroup {
    Any,
    MainHand,
    OffHand,
    Hand,
    Feet,
    Legs,
    Chest,
    Head,
    Armor,
    Body,
    Saddle,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AttributeModifierDisplay {
    Default,
    Hidden,
    Override(String),
}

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
///
/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/entity/player/ResolvableProfile.java
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ResolvableProfile {
    pub name: Option<String>,
    pub uuid: Option<uuid::Uuid>,
    pub properties: Vec<ProfileProperty>,
    /// The textures that replace those of the skin
    pub body: Option<String>,
    pub cape: Option<String>,
    pub elytra: Option<String>,
    /// Whether the replaced model is the slim one
    pub slim: Option<bool>,
    /// Whether the client has to find out the rest on its own
    pub dynamic: bool,
}

/// Equipment slot for equippable items
///
/// Network IDs are NOT sequential — they match the Java protocol wire format.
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
    pub equip_sound: Option<Sound>,
    pub model: Option<String>,
    pub camera_overlay: Option<String>,
    pub allowed_entities: Option<HolderSet>,
    pub dispensable: bool,
    pub swappable: bool,
    pub damage_on_hurt: bool,
    pub equip_on_interact: bool,
    pub can_be_sheared: bool,
    pub shearing_sound: Option<Sound>,
}

/// A registry holder set encoded either as a tag or as explicit numeric IDs.
///
/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/item/component/HolderSet.java
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HolderSet {
    Tag(String),
    Direct(Vec<i32>),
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
    /// The potion type ID (ordinal from the Potion registry), -1 if there is none
    pub potion_id: i32,
    /// Custom color override (-1 means no custom color)
    pub custom_color: i32,
    pub custom_effects: Vec<MobEffectInstance>,
    pub custom_name: Option<String>,
}

impl PotionContents {
    /// Create a new potion contents with just the potion ID
    pub fn new(potion_id: i32) -> Self {
        Self { potion_id, custom_color: -1, custom_effects: Vec::new(), custom_name: None }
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
    pub pattern: TrimPatternHolder,
}

/// Ported from: `ArmorTrim.TrimMaterial`
#[derive(Debug, Clone, PartialEq)]
pub struct TrimMaterial {
    /// The key of the colors, e.g. `minecraft:trims/color_palettes/diamond`
    pub palette_id: String,
    /// Text component (JSON)
    pub description: String,
}

/// Ported from: `ArmorTrim.TrimPattern`
#[derive(Debug, Clone, PartialEq)]
pub struct TrimPattern {
    /// Asset ID (resource location like "minecraft:coast")
    pub asset_id: String,
    /// Text component (JSON)
    pub description: String,
    /// Whether this is a decal pattern
    pub decal: bool,
}

/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/item/component/Instrument.java
#[derive(Debug, Clone, PartialEq)]
pub struct Instrument {
    pub sound_event: Sound,
    pub use_duration: f32,
    pub range: f32,
    pub durability_damage: i32,
    /// Text component (JSON)
    pub description: String,
}

/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/item/component/JukeboxSong.java
#[derive(Debug, Clone, PartialEq)]
pub struct JukeboxSong {
    pub sound_event: Sound,
    /// Text component (JSON)
    pub description: String,
    pub length_in_seconds: f32,
    pub comparator_output: i32,
}

/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/entity/metadata/PaintingVariant.java
#[derive(Debug, Clone, PartialEq)]
pub struct PaintingVariant {
    pub width: i32,
    pub height: i32,
    pub asset_id: String,
    /// Text component (JSON)
    pub title: Option<String>,
    /// Text component (JSON)
    pub author: Option<String>,
}

/// The data of an entity or a block entity, and the ID of its type
///
/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/item/component/TypedEntityData.java
#[derive(Debug, Clone, PartialEq)]
pub struct TypedEntityData {
    pub type_id: i32,
    pub tag: RawNbt,
}

/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/item/component/BeehiveOccupant.java
#[derive(Debug, Clone, PartialEq)]
pub struct BeehiveOccupant {
    pub entity_data: TypedEntityData,
    pub ticks_in_hive: i32,
    pub min_ticks_in_hive: i32,
}

/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/entity/metadata/GlobalPos.java
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlobalPos {
    pub dimension: String,
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/item/component/LodestoneTracker.java
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LodestoneTracker {
    pub target: Option<GlobalPos>,
    pub tracked: bool,
}

/// Ported from: `Fireworks.FireworkExplosion`
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FireworkExplosion {
    pub shape_id: i32,
    pub colors: Vec<i32>,
    pub fade_colors: Vec<i32>,
    pub has_trail: bool,
    pub has_twinkle: bool,
}

/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/item/component/Fireworks.java
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fireworks {
    pub flight_duration: i32,
    pub explosions: Vec<FireworkExplosion>,
}

/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/item/component/BannerPatternLayer.java
#[derive(Debug, Clone, PartialEq)]
pub struct BannerPatternLayer {
    pub pattern: Holder<BannerPattern>,
    pub color_id: i32,
}

/// Ported from: `BannerPatternLayer.BannerPattern`
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BannerPattern {
    pub asset_id: String,
    pub translation_key: String,
}

impl DataComponents {
    /// Create an empty components collection
    pub const fn new() -> Self {
        Self { entries: None }
    }

    fn entries(&self) -> &[Entry] {
        self.entries.as_ref().map_or(&[], |entries| entries)
    }

    /// Where the type is, or where it would have to be added
    fn position(&self, component_type: DataComponentType) -> Result<usize, usize> {
        self.entries().binary_search_by_key(&component_type, |(component_type, _)| *component_type)
    }

    /// Sets the value of a type, or `None` if it is explicitly removed.
    fn set(&mut self, component_type: DataComponentType, value: Option<DataComponentValue>) {
        let position = self.position(component_type);
        // Many have a single one. The space for four that a list starts with would be wasted.
        let entries = self.entries.get_or_insert_with(|| Interned::own(Vec::with_capacity(1)));
        let entries = Interned::make_mut(entries);
        match position {
            Ok(index) => entries[index].1 = value,
            Err(index) => entries.insert(index, (component_type, value)),
        }
    }

    /// Gives back the memory that was only there for more components.
    pub(super) fn shrink_to_fit(&mut self) {
        if let Some(entries) = &mut self.entries {
            Interned::make_mut(entries).shrink_to_fit();
        }
    }

    /// Get a component value
    pub fn get(&self, component_type: DataComponentType) -> Option<&DataComponentValue> {
        self.entries()[self.position(component_type).ok()?].1.as_ref()
    }

    /// Set a component value
    pub fn put(&mut self, component_type: DataComponentType, value: DataComponentValue) {
        self.set(component_type, Some(value));
    }

    /// How many bytes the list needs, without what its values have on their own
    pub(super) fn list_size(&self) -> usize {
        // The two numbers are those of the `Arc`
        let list = 2 * size_of::<usize>() + size_of::<Vec<Entry>>();
        self.entries.as_ref().map_or(0, |entries| list + entries.capacity() * size_of::<Entry>())
    }

    /// Remove a component. One that is explicitly removed stays so.
    pub fn remove(&mut self, component_type: DataComponentType) -> Option<DataComponentValue> {
        let index = self.position(component_type).ok()?;
        self.entries()[index].1.as_ref()?;
        let entries = Interned::make_mut(self.entries.as_mut()?);
        let (_, value) = entries.remove(index);
        if entries.is_empty() {
            self.entries = None;
        }
        value
    }

    /// Explicitly remove a component inherited from the item's base components.
    pub fn mark_removed(&mut self, component_type: DataComponentType) {
        self.set(component_type, None);
    }

    /// Whether this patch explicitly removes `component_type`.
    pub fn is_removed(&self, component_type: DataComponentType) -> bool {
        self.position(component_type).is_ok_and(|index| self.entries()[index].1.is_none())
    }

    /// Applies this Java `DataComponentsPatch` over `base`.
    ///
    /// This is Java `DataComponents.putAll`: additions and replacements win first, then each
    /// explicit null entry removes the corresponding inherited component.
    pub fn apply_patch_to(&self, base: &mut DataComponents) {
        for (component_type, value) in self.entries() {
            match value {
                Some(value) => base.put(*component_type, value.clone()),
                None => {
                    base.remove(*component_type);
                }
            }
        }
    }

    /// Check if a component exists
    pub fn contains(&self, component_type: DataComponentType) -> bool {
        self.get(component_type).is_some()
    }

    /// The components and their values, ordered by the type
    pub fn iter(&self) -> impl Iterator<Item = (DataComponentType, &DataComponentValue)> {
        self.entries().iter().filter_map(|(component_type, value)| Some((*component_type, value.as_ref()?)))
    }

    /// The default components that the item does not have, ordered by the type
    pub fn removed_types(&self) -> impl Iterator<Item = DataComponentType> + '_ {
        self.entries().iter().filter(|(_, value)| value.is_none()).map(|(component_type, _)| *component_type)
    }

    /// Component kinds present in this patch. Used by custom-item predicate contexts without
    /// exposing the backing map for mutation.
    pub fn component_types(&self) -> impl Iterator<Item = DataComponentType> + '_ {
        self.iter().map(|(component_type, _)| component_type)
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
            DataComponentValue::Equippable(Box::new(equippable)),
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
        self.put(DataComponentType::Trim, DataComponentValue::Trim(Box::new(trim)));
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
            DataComponentValue::Instrument(Box::new(instrument)),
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
            DataComponentValue::ProvidesTrimMaterial(Box::new(material)),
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
            DataComponentValue::JukeboxPlayable(Box::new(song)),
        );
    }

    /// Set potion contents component
    pub fn set_potion_contents(&mut self, potion_contents: PotionContents) {
        self.put(
            DataComponentType::PotionContents,
            DataComponentValue::PotionContents(Box::new(potion_contents)),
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
            DataComponentValue::WrittenBookContent(Box::new(content)),
        );
    }

    /// Set player profile
    pub fn set_profile(&mut self, profile: ResolvableProfile) {
        self.put(
            DataComponentType::Profile,
            DataComponentValue::Profile(Box::new(profile)),
        );
    }

    /// Get number of components
    pub fn len(&self) -> usize {
        self.iter().count()
    }

    /// Check if empty
    pub fn is_empty(&self) -> bool {
        self.entries.is_none()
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

impl From<TryGetError> for ComponentReadError {
    fn from(_: TryGetError) -> Self {
        Self::BufferTooShort
    }
}

impl From<crate::nesting::TooDeep> for ComponentReadError {
    fn from(error: crate::nesting::TooDeep) -> Self {
        Self::InvalidData(error.to_string())
    }
}

impl From<crate::memory::TooLarge> for ComponentReadError {
    fn from(error: crate::memory::TooLarge) -> Self {
        Self::InvalidData(error.to_string())
    }
}

impl From<ComponentReadError> for crate::error::JavaProtocolError {
    fn from(error: ComponentReadError) -> Self {
        Self::Decoding(error.to_string())
    }
}

/// Read a VarInt from the buffer
pub(super) fn read_varint(buf: &mut Bytes) -> Result<i32, ComponentReadError> {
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
pub(super) fn read_count(buf: &mut Bytes) -> Result<usize, ComponentReadError> {
    let count = usize::try_from(read_varint(buf)?)
        .map_err(|_| ComponentReadError::InvalidData("Negative length".to_string()))?;
    if buf.remaining() < count {
        return Err(ComponentReadError::BufferTooShort);
    }
    Ok(count)
}

/// Read a string from the buffer
pub(super) fn read_string(buf: &mut Bytes) -> Result<String, ComponentReadError> {
    packet::read_string(buf).map_err(|e| ComponentReadError::InvalidData(e.to_string()))
}

pub(super) fn read_key(buf: &mut Bytes) -> Result<String, ComponentReadError> {
    packet::read_key(buf).map_err(|e| ComponentReadError::InvalidData(e.to_string()))
}

/// The values that may be around another one in NBT, and the bytes of all of it, as in Java
const MAX_NBT_DEPTH: usize = 512;
const MAX_NBT_LENGTH: usize = 2_097_152;

/// NBT that is kept as its bytes, which takes far less memory than its values. The entries of
/// compounds are sorted, so that the same data has the same bytes.
#[derive(Clone, PartialEq)]
pub struct RawNbt(Box<[u8]>);

impl RawNbt {
    pub(super) fn read_from(buf: &mut Bytes) -> Result<Self, ComponentReadError> {
        let tag_type = buf.try_get_u8()?;
        let mut limited = buf.slice(..buf.len().min(MAX_NBT_LENGTH));
        let length = limited.len();
        let mut sorted = vec![tag_type];
        sort_nbt_payload(&mut limited, tag_type, MAX_NBT_DEPTH, &mut sorted)?;
        buf.advance(length - limited.len());
        Ok(Self(sorted.into()))
    }

    pub(super) fn write_to(&self, buf: &mut BytesMut) {
        buf.extend_from_slice(&self.0);
    }

    /// The values. An error means that they take too much memory.
    pub fn values(&self) -> Result<nbtx::Value, ComponentReadError> {
        read_nbt(&mut Bytes::copy_from_slice(&self.0))
    }
}

impl From<&nbtx::Value> for RawNbt {
    fn from(value: &nbtx::Value) -> Self {
        let mut bytes = BytesMut::new();
        write_nbt(&mut bytes, value);
        Self(bytes[..].into())
    }
}

impl std::fmt::Debug for RawNbt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.values() {
            Ok(value) => value.fmt(f),
            Err(_) => write!(f, "NBT of {} bytes", self.0.len()),
        }
    }
}

/// Read network NBT, which has no name, from the buffer. Its values count for the memory of the packet: Java only
/// limits their bytes, but the smallest ones take one byte there and [`nbtx::Value`] 56 here.
///
/// Ported from: `MinecraftTypes.readAnyTag`
pub fn read_nbt(buf: &mut Bytes) -> Result<nbtx::Value, ComponentReadError> {
    let tag_type = buf.try_get_u8()?;
    let mut limited = buf.slice(..buf.len().min(MAX_NBT_LENGTH));
    let length = limited.len();
    let value = crate::memory::of_a_packet(|| read_nbt_payload(&mut limited, tag_type, MAX_NBT_DEPTH))?;
    buf.advance(length - limited.len());
    Ok(value)
}

/// Write what [`read_nbt`] reads.
///
/// Ported from: `MinecraftTypes.writeAnyTag`
pub fn write_nbt(buf: &mut BytesMut, value: &nbtx::Value) {
    buf.put_u8(nbt_type(value));
    write_nbt_payload(buf, value);
}

/// What a tag is called, for errors. The tag itself could be many megabytes long.
pub(crate) fn nbt_type_name(value: &nbtx::Value) -> &'static str {
    const NAMES: [&str; 13] = [
        "nothing", "a byte", "a short", "an int", "a long", "a float", "a double", "a byte array", "a string", "a list",
        "a compound", "an int array", "a long array",
    ];
    NAMES[usize::from(nbt_type(value))]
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
    let write_string = |buf: &mut BytesMut, bytes: &[u8]| {
        buf.put_u16(bytes.len() as u16);
        buf.put_slice(bytes);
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
        nbtx::Value::String(string) => write_string(buf, &to_modified_utf8(string)),
        nbtx::Value::List(list) => {
            buf.put_u8(list.first().map_or(0, nbt_type));
            buf.put_i32(list.len() as i32);
            list.iter().for_each(|value| write_nbt_payload(buf, value));
        }
        nbtx::Value::Compound(map) => {
            // The same data has the same bytes this way
            let mut entries: Vec<_> = map.iter().map(|(name, value)| (to_modified_utf8(name), value)).collect();
            entries.sort_unstable_by(|(one, _), (other, _)| one.cmp(other));
            for (name, value) in entries {
                buf.put_u8(nbt_type(value));
                write_string(buf, &name);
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
    let length = usize::from(buf.try_get_u16()?);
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

/// Reads the length of an array and its values
fn read_nbt_array<T>(
    buf: &mut Bytes,
    read: impl Fn(&mut Bytes) -> Result<T, TryGetError>,
) -> Result<Vec<T>, ComponentReadError> {
    let length = buf.try_get_i32()?;
    let length = usize::try_from(length)
        .map_err(|_| ComponentReadError::InvalidData(format!("Negative array length {length}")))?;
    if buf.len() / size_of::<T>() < length {
        return Err(ComponentReadError::BufferTooShort);
    }
    Ok((0..length).map(|_| read(buf)).collect::<Result<_, _>>()?)
}

/// Reads a value without its type, which may have `depth` others inside of each other.
///
/// Every level of the NBT needs the stack of this once more, so what isn't nested is read elsewhere.
///
/// Ported from: `NBTInputStream.deserialize`
fn read_nbt_payload(buf: &mut Bytes, tag_type: u8, depth: usize) -> Result<nbtx::Value, ComponentReadError> {
    match tag_type {
        9 => read_nbt_list(buf, depth),
        10 => read_nbt_compound(buf, depth),
        _ => read_flat_nbt(buf, tag_type),
    }
}

/// Arrays of longs
const LAST_NBT_TYPE: u8 = 12;

fn unknown_nbt_type(tag_type: u8) -> ComponentReadError {
    ComponentReadError::InvalidData(format!("Unknown NBT tag type: {tag_type}"))
}

fn deeper(depth: usize) -> Result<usize, ComponentReadError> {
    depth.checked_sub(1).ok_or_else(|| ComponentReadError::InvalidData("NBT is nested too deeply".to_string()))
}

fn read_nbt_list(buf: &mut Bytes, depth: usize) -> Result<nbtx::Value, ComponentReadError> {
    let element_type = buf.try_get_u8()?;
    let length = usize::try_from(buf.try_get_i32()?).unwrap_or(0);
    if element_type > LAST_NBT_TYPE {
        return Err(unknown_nbt_type(element_type));
    }
    // Without a type there is nothing in it, whatever the length says
    let length = if element_type == 0 { 0 } else { length };
    // Every value has at least one byte
    if length > buf.len() {
        return Err(ComponentReadError::BufferTooShort);
    }
    let mut list = crate::memory::list(length)?;
    for _ in 0..length {
        list.push(read_nbt_payload(buf, element_type, deeper(depth)?)?);
    }
    Ok(nbtx::Value::List(list))
}

fn read_nbt_compound(buf: &mut Bytes, depth: usize) -> Result<nbtx::Value, ComponentReadError> {
    let mut map = HashMap::new();
    loop {
        let tag_type = buf.try_get_u8()?;
        if tag_type == 0 {
            return Ok(nbtx::Value::Compound(map));
        }
        let name = read_nbt_string(buf)?;
        let value = read_nbt_payload(buf, tag_type, deeper(depth)?)?;
        if map.len() == map.capacity() {
            // It starts with four places, and then has twice as many each time
            crate::memory::spend(map.capacity().max(4) * size_of::<(String, nbtx::Value)>())?;
        }
        map.insert(name, value);
    }
}

/// Copies a value as [`write_nbt`] would write it, with the errors of [`read_nbt_payload`]
fn sort_nbt_payload(
    buf: &mut Bytes,
    tag_type: u8,
    depth: usize,
    sorted: &mut Vec<u8>,
) -> Result<(), ComponentReadError> {
    match tag_type {
        9 => {
            let element_type = buf.try_get_u8()?;
            let length = buf.try_get_i32()?;
            let length = if element_type == 0 { 0 } else { length.max(0) };
            sorted.push(if length == 0 { 0 } else { element_type });
            sorted.extend(length.to_be_bytes());
            for _ in 0..length {
                sort_nbt_payload(buf, element_type, deeper(depth)?, sorted)?;
            }
        }
        10 => sort_nbt_compound(buf, depth, sorted)?,
        _ => drop(copy_nbt(buf, sorted, |buf| read_flat_nbt(buf, tag_type))?),
    }
    Ok(())
}

fn sort_nbt_compound(buf: &mut Bytes, depth: usize, sorted: &mut Vec<u8>) -> Result<(), ComponentReadError> {
    let mut entries: Vec<std::ops::Range<usize>> = Vec::new();
    loop {
        let tag_type = buf.try_get_u8()?;
        if tag_type == 0 {
            break;
        }
        let start = sorted.len();
        sorted.push(tag_type);
        copy_nbt(buf, sorted, read_nbt_string)?;
        sort_nbt_payload(buf, tag_type, deeper(depth)?, sorted)?;
        entries.push(start..sorted.len());
    }
    // Behind the type and the length of the name
    let name = |entry: &std::ops::Range<usize>| {
        let entry = &sorted[entry.clone()];
        &entry[3..3 + usize::from(u16::from_be_bytes([entry[1], entry[2]]))]
    };
    if !entries.is_sorted_by(|one, other| name(one) < name(other)) {
        let start = entries[0].start;
        // The last one with a name counts
        entries.reverse();
        entries.sort_by(|one, other| name(one).cmp(name(other)));
        entries.dedup_by(|one, other| name(one) == name(other));
        let entries: Vec<_> = entries.into_iter().map(|entry| &sorted[entry]).collect();
        let entries = entries.concat();
        sorted.truncate(start);
        sorted.extend(entries);
    }
    sorted.push(0);
    Ok(())
}

/// Copies the bytes that something is read from
fn copy_nbt<T>(
    buf: &mut Bytes,
    copy: &mut Vec<u8>,
    read: impl FnOnce(&mut Bytes) -> Result<T, ComponentReadError>,
) -> Result<T, ComponentReadError> {
    let start = buf.clone();
    let value = read(buf)?;
    copy.extend_from_slice(&start[..start.len() - buf.len()]);
    Ok(value)
}
#[inline(never)]
fn read_flat_nbt(buf: &mut Bytes, tag_type: u8) -> Result<nbtx::Value, ComponentReadError> {
    use nbtx::Value;
    Ok(match tag_type {
        // An end shouldn't be read directly
        0 => Value::Compound(HashMap::new()),
        1 => Value::Byte(buf.try_get_i8()?),
        2 => Value::Short(buf.try_get_i16()?),
        3 => Value::Int(buf.try_get_i32()?),
        4 => Value::Long(buf.try_get_i64()?),
        5 => Value::Float(buf.try_get_f32()?),
        6 => Value::Double(buf.try_get_f64()?),
        7 => Value::ByteArray(read_nbt_array(buf, Bytes::try_get_u8)?),
        8 => Value::String(read_nbt_string(buf)?),
        11 => Value::IntArray(read_nbt_array(buf, Bytes::try_get_i32)?),
        12 => Value::LongArray(read_nbt_array(buf, Bytes::try_get_i64)?),
        _ => return Err(unknown_nbt_type(tag_type)),
    })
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
    fn nbt_ends_before_the_stack_and_the_memory_do() {
        let nested = |depth: usize| {
            let mut lists = vec![9];
            lists.extend([9, 0, 0, 0, 1].repeat(depth - 1));
            lists.extend([0, 0, 0, 0, 0]);
            read_nbt(&mut lists.into())
        };
        assert!(nested(513).is_ok());
        assert!(nested(514).is_err());
        assert!(nested(1_000_000).is_err());

        let compounds = [10].into_iter().chain([10, 0, 0].repeat(1_000_000)).collect::<Vec<_>>();
        assert!(read_nbt(&mut compounds.into()).is_err());

        let array = |length: usize| read_nbt(&mut [&[7], &(length as i32).to_be_bytes()[..], &vec![0; length]].concat().into());
        assert!(array(2_097_152 - 4).is_ok());
        assert!(array(2_097_152 - 3).is_err());

        // Two billion entries of nothing
        let mut nothing = Bytes::from_static(&[9, 0, 0x7F, 0xFF, 0xFF, 0xFF]);
        assert_eq!(read_nbt(&mut nothing).unwrap(), nbtx::Value::List(Vec::new()));
        assert!(nothing.is_empty());
        // The type has to be one, even if nothing of it follows
        assert!(read_nbt(&mut Bytes::from_static(&[9, 12, 0, 0, 0, 0])).is_ok());
        assert!(read_nbt(&mut Bytes::from_static(&[9, 13, 0, 0, 0, 0])).is_err());
        for array in [7, 11, 12] {
            assert!(read_nbt(&mut vec![array, 0xFF, 0xFF, 0xFF, 0xFF].into()).is_err());
        }
    }

    #[test]
    fn nbt_is_kept_in_little_memory_and_sorted() {
        let read = |bytes: &[u8]| RawNbt::read_from(&mut Bytes::copy_from_slice(bytes));
        // {b: {d: 1b, c: 2b}, a: 3b, b: [an empty list of bytes]}, and a byte that isn't part of it
        let mut bytes = Bytes::from_static(&[
            10, 10, 0, 1, b'b', 1, 0, 1, b'd', 1, 1, 0, 1, b'c', 2, 0, 1, 0, 1, b'a', 3, 9, 0, 1, b'b', 1, 0, 0, 0, 0,
            0, 42,
        ]);
        let tag = RawNbt::read_from(&mut bytes).unwrap();
        assert_eq!(bytes, [42][..]);
        assert_eq!(*tag.0, [10, 1, 0, 1, b'a', 3, 9, 0, 1, b'b', 0, 0, 0, 0, 0, 0][..]);
        assert_eq!(RawNbt::from(&tag.values().unwrap()), tag);
        let nested = read(&[10, 10, 0, 1, b'b', 1, 0, 1, b'd', 1, 1, 0, 1, b'c', 2, 0, 0]).unwrap();
        assert_eq!(*nested.0, [10, 10, 0, 1, b'b', 1, 0, 1, b'c', 2, 1, 0, 1, b'd', 1, 0, 0][..]);

        // Two million bytes would be 117 MB as values
        let many = [&[9, 1], &2_000_000i32.to_be_bytes()[..], &[0; 2_000_000]].concat();
        let kept = read(&many).unwrap();
        assert_eq!(kept.0[..], many[..]);
        assert!(kept.values().is_err());
        assert!(read(&[9, 1, 0, 0, 0, 2, 0]).is_err());
        assert!(read(&[10, 1, 0, 1, 0xC3, 0, 0]).is_err());

        let nested = |depth: usize| read(&[&[10], &[10, 0, 0].repeat(depth)[..], &vec![0; depth + 1]].concat());
        assert!(nested(512).is_ok_and(|tag| tag.values().is_ok()));
        assert!(nested(513).is_err());
        assert!(nested(500_000).is_err());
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
    fn a_removed_component_is_something_else_than_none() {
        use DataComponentType::{Damage, Lore, MaxDamage, Unbreakable};
        let mut patch = DataComponents::new();
        assert!(patch.is_empty() && patch.get(Damage).is_none() && !patch.is_removed(Damage));
        assert_eq!(patch.remove(Damage), None);

        patch.put(Lore, DataComponentValue::StringList(vec!["a".to_string()]));
        patch.mark_removed(Unbreakable);
        patch.put(MaxDamage, DataComponentValue::Int(1));
        patch.mark_removed(Damage);
        // In the order of the types, whatever came first
        assert_eq!(patch.component_types().collect::<Vec<_>>(), [MaxDamage, Lore]);
        assert_eq!(patch.removed_types().collect::<Vec<_>>(), [Damage, Unbreakable]);
        assert_eq!((patch.len(), patch.is_empty()), (2, false));
        assert!(!patch.contains(Damage) && patch.is_removed(Damage) && !patch.is_removed(Lore));

        // Taking away a value doesn't take away that it is removed
        assert_eq!(patch.remove(Damage), None);
        assert!(patch.is_removed(Damage));
        patch.put(Damage, DataComponentValue::Int(7));
        assert_eq!((patch.get_int(Damage), patch.is_removed(Damage)), (Some(7), false));
        assert_eq!(patch.remove(Damage), Some(DataComponentValue::Int(7)));
        assert!(!patch.contains(Damage) && !patch.is_removed(Damage));

        let mut only_removed = DataComponents::new();
        only_removed.mark_removed(Damage);
        assert_eq!((only_removed.len(), only_removed.is_empty()), (0, false));
        assert_ne!(only_removed, DataComponents::new());
    }

    #[test]
    fn a_copy_of_components_changes_on_its_own() {
        let mut one = DataComponents::new();
        one.set_damage(1);
        let mut other = one.clone();
        assert_eq!(one, other);
        other.set_damage(2);
        other.set_custom_name("name".to_string());
        assert_eq!(one.get_int(DataComponentType::Damage), Some(1));
        assert!(!one.contains(DataComponentType::CustomName));
        other.remove(DataComponentType::CustomName);
        assert_ne!(one, other);
        other.set_damage(1);
        assert_eq!(one, other);
        assert!(one.remove(DataComponentType::Damage).is_some() && one.is_empty());
        assert_eq!(one, DataComponents::new());
        assert!(other.contains(DataComponentType::Damage));
    }

    /// Every item and every default component of an item has these.
    #[test]
    fn components_are_small() {
        assert_eq!(size_of::<DataComponents>(), 8);
        assert_eq!(size_of::<DataComponentValue>(), 32);
        assert_eq!(size_of::<Entry>(), 40);
        assert_eq!(size_of::<Option<ItemStackTemplate>>(), 24);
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
}
