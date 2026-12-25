//! Java protocol data types
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/data/
//! Link: https://github.com/GeyserMC/MCProtocolLib/tree/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/data

mod attribute;
mod builtin_sound;
pub mod chunk;
pub mod command;
pub mod component;
mod effect;
mod entity_type;
pub mod level;
pub mod nbt_component;
pub mod particle;
mod resource_key;
pub mod scoreboard;
mod sound;

pub use attribute::AttributeType;
pub use builtin_sound::{builtin_sound_count, builtin_sound_name};
pub use chunk::{BitStorage, ChunkSection, DataPalette, PaletteType};
pub use command::{
    CommandNode, CommandParser, CommandProperties, CommandType, StringParserType, SuggestionType,
};
pub use component::{
    read_armor_trim,
    read_data_component_patch, read_untrusted_component_patch,
    read_instrument_holder,
    read_jukebox_song_holder,
    // NBT reading (for callers that need the decoded value, not just to advance the buffer)
    read_nbt,
    write_nbt,
    skip_component_value, write_data_component_patch,
    skip_data_component_patch,
    skip_item_stack_template,
    // NBT skipping functions
    skip_nbt,
    skip_nbt_payload,
    // Item stack skipping
    read_container,
    skip_optional_item_stack,
    ArmorTrim,
    AttackRange,
    AttributeModifierDisplay,
    AttributeModifierOperation,
    // Component reading functions
    ComponentReadError,
    CustomModelData, DataComponentType,
    DataComponentValue,
    DataComponents,
    Consumable,
    Enchantment,
    EquipmentSlot,
    EquipmentSlotGroup,
    Equippable,
    Filterable,
    FoodProperties,
    HolderSet,
    // New in protocol 775 (26.1) - see doc comments for wiring status
    Instrument,
    InstrumentHolder,
    ItemEnchantments,
    ItemStackTemplate,
    KineticWeapon,
    KineticWeaponCondition,
    ItemAttributeModifierEntry,
    ItemAttributeModifiers,
    JukeboxSong,
    JukeboxSongHolder,
    PotionContents,
    ProfileProperty,
    ResolvableProfile,
    TooltipDisplay,
    SwingAnimation,
    ToolData,
    TrimMaterial,
    TrimMaterialHolder,
    UseCooldown,
    UseEffects,
    WritableBookContent,
    WrittenBookContent,
};
pub use effect::Effect;
pub use entity_type::EntityType;
pub use level::{
    BlockEntityInfo, BlockEntityType, ClockNetworkState, HeightmapTypes, LightUpdateData,
};
pub use nbt_component::NbtComponentSerializer;
pub use particle::{BlockParticleInfo, Particle, ParticleData, ParticleType, PositionSource, WeightedList};
pub use resource_key::ResourceKey;
pub use scoreboard::{NumberFormat, ScoreboardPosition};
pub use sound::{Sound, SoundCategory};
