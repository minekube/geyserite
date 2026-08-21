//! Java protocol data types
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/data/
//! Link: https://github.com/GeyserMC/MCProtocolLib/tree/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/data

mod attribute;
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
pub use chunk::{BitStorage, ChunkSection, DataPalette, PaletteType};
pub use entity_type::EntityType;
pub use command::{
    CommandNode, CommandParser, CommandProperties, CommandType,
    StringParserType, SuggestionType,
};
pub use component::{
    DataComponentType, DataComponents, DataComponentValue,
    Enchantment, Filterable, ItemEnchantments,
    WritableBookContent, WrittenBookContent,
    ResolvableProfile, ProfileProperty,
    Equippable, EquipmentSlot, HolderSet,
    PotionContents, TooltipDisplay, UseCooldown,
    ArmorTrim, TrimMaterialHolder, TrimMaterial,
    // New in protocol 775 (26.1) - see doc comments for wiring status
    Instrument, InstrumentHolder, JukeboxSong, JukeboxSongHolder,
    read_instrument_holder, read_jukebox_song_holder,
    // Component reading functions
    ComponentReadError, skip_component_value, skip_data_component_patch, read_armor_trim,
    read_data_component_patch,
    // Item stack skipping
    skip_optional_item_stack, skip_item_stack_template,
    // NBT skipping functions
    skip_nbt, skip_nbt_payload,
    // NBT reading (for callers that need the decoded value, not just to advance the buffer)
    read_nbt,
};
pub use effect::Effect;
pub use level::{BlockEntityInfo, BlockEntityType, ClockNetworkState, HeightmapTypes, LightUpdateData};
pub use particle::{BlockParticleInfo, Particle, ParticleData, ParticleType, WeightedList};
pub use nbt_component::NbtComponentSerializer;
pub use resource_key::ResourceKey;
pub use scoreboard::{NumberFormat, ScoreboardPosition};
pub use sound::{Sound, SoundCategory};
