//! Java protocol data types
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/data/
//! Link: https://github.com/GeyserMC/MCProtocolLib/tree/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/data

mod attribute;
mod builtin_sound;
pub mod chunk;
pub mod command;
pub mod component;
pub mod component_codec;
mod effect;
mod entity_type;
pub mod level;
pub mod nbt_component;
pub mod particle;
pub(crate) mod recipe;
mod resource_key;
mod shared_components;
mod sound;

pub use attribute::AttributeType;
pub use builtin_sound::{builtin_sound_count, builtin_sound_name};
pub use chunk::{BitStorage, ChunkSection, DataPalette, PaletteType};
pub use command::{
    CommandNode, CommandParser, CommandProperties, CommandType, SuggestionType,
};
pub use component_codec::{
    read_data_component_patch, read_exact_component_matcher, read_item_stack_template,
    read_trim_pattern_holder, read_untrusted_component_patch, write_data_component_patch,
    write_item_stack_template,
};
pub use component::{
    // NBT reading (for callers that need the decoded value, not just to advance the buffer)
    read_nbt,
    write_nbt,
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
    PotDecorations,
    SwingAnimation,
    SwingAnimationType,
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
pub use nbt_component::{component_from_json, NbtComponentSerializer};
pub use particle::{BlockParticleInfo, Particle, ParticleData, ParticleType, PositionSource, WeightedList};
pub use resource_key::ResourceKey;
pub use shared_components::forget_unused_components;
pub use sound::{Sound, SoundCategory};
