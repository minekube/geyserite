//! Utility functions and types
//!
//! Ported from: org/geysermc/geyser/util/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/util

pub mod chunk;
pub mod dimension;
pub mod math;
pub mod sign;
pub mod sound;

pub use chunk::{index_yzx_to_xzy, index_xzy_to_yzx, block_position, square_to_circle, EMPTY_BIOME_DATA, EMPTY_CHUNK_SECTION_SIZE};
pub use dimension::{java_to_bedrock, get_temporary_dimension, BEDROCK_FOG_HELL};
pub use math::{wrap_degrees, wrap_degrees_f32, clamp, floor, ceil, floor_div};
pub use sign::{get_character_width, get_sign_width_max, wrap_sign_text, SIGN_WIDTH_MAX, HANGING_SIGN_WIDTH_MAX};
pub use sound::{play_sound, translate_play_sound, to_sound_event};
