//! Utility functions and types
//!
//! Ported from: org/geysermc/geyser/util/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/util

pub mod asset_utils;
pub mod attribute;
pub(crate) mod background;
pub mod block_entity_utils;
pub mod block_utils;
pub mod build_data;
pub mod byte_store;
pub mod chunk;
pub mod code_of_conduct;
pub mod color_utils;
pub mod cooldown_utils;
pub mod cpu_utils;
pub mod dimension;
pub mod entity_utils;
pub mod expiring_cache;
pub(crate) mod fair_queue;
pub mod file_utils;
pub mod floodgate;
pub mod fraction;
pub mod geyser_integrated_pack_util;
pub mod glider_utils;
pub mod interaction_result;
pub mod interactive_tag;
pub mod inventory_utils;
pub mod item_utils;
pub mod json_utils;
pub(crate) mod lenient_json;
pub mod login_encryption;
pub mod math;
pub mod metrics;
pub mod minecraft_key;
pub mod minecraft_version;
pub mod nbt_map;
pub mod news_handler;
pub mod news_item;
pub mod player_list_utils;
pub mod plugin_message_utils;
pub(crate) mod remote_zip;
pub mod repeats;
pub mod settings_utils;
pub mod sign;
pub mod sound;
pub mod statistics;
pub mod structure_block_utils;
pub mod system;
pub mod throwing_bi_consumer;
pub mod version_check_utils;
pub mod web;
pub mod web_utils;
pub(crate) mod written_packets;

pub(crate) use geyserite_protocol_java::interner;

pub use attribute::{calculate_value as calculate_attribute_value, Attribute, AttributeModifier, ModifierOperation};
pub use block_utils::{
    get_block_position_on_face, get_clean_identifier, get_mining_fatigue_slowdown, get_mining_speed_amplification,
    reciprocal, BlockPos, BlockUtils, Direction,
};
pub use chunk::{
    block_position, index_xzy_to_yzx, index_yzx_to_xzy, square_to_circle, EMPTY_BIOME_DATA, EMPTY_CHUNK_SECTION_SIZE,
};
pub use color_utils::{
    argb_alpha, argb_blue, argb_color, argb_green, argb_opaque, argb_red, distance as color_distance,
    extract_all_colors, mix_dyes, to_hsv, Hsv,
};
pub use cooldown_utils::{clear_cooldown, set_cooldown_hit_time, tick_cooldown};
pub use cpu_utils::try_get_processor_name;
pub use dimension::{get_temporary_dimension, java_to_bedrock, BEDROCK_FOG_HELL};
pub use file_utils::{
    ensure_dir, load_json, load_json_file, read_to_bytes, read_to_string, write_json, FileError, FileUtils,
};
pub use fraction::Fraction;
pub use geyser_integrated_pack_util::{INTEGRATED_PACK_UUID, OPTIONAL_PACK_UUID};
pub use geyserite_api::TriState;
pub use interaction_result::InteractionResult;
pub use interactive_tag::InteractiveTag;
pub use inventory_utils::{
    close_inventory, open_inventory, open_pending_inventory, update_cursor, MAGIC_VIRTUAL_INVENTORY_HACK,
};
pub use json_utils::{
    from_bytes as json_from_bytes, from_stream as json_from_stream, from_stream_typed as json_from_stream_typed,
    parse_json,
};
pub use login_encryption::{
    build_and_show_consent_window, build_and_show_login_window, build_and_show_microsoft_code_window,
    build_and_show_token_expired_window,
};
pub use math::{
    ceil, clamp, clamp_f32, clamp_f64, constrain, floor, floor_div, wrap_degrees, wrap_degrees_f32, MathUtils,
};
pub use metrics::Metrics;
pub use minecraft_key::{with_namespace, MinecraftKey};
pub use minecraft_version::MinecraftVersion;
pub use news_handler::NewsHandler;
pub use player_list_utils::{batch_send_player_list_add, batch_send_player_list_remove};
pub use plugin_message_utils::{get_geyser_brand_data, send_message as send_plugin_message};
pub use sign::{get_character_width, get_sign_width_max, wrap_sign_text, HANGING_SIGN_WIDTH_MAX, SIGN_WIDTH_MAX};
pub use sound::{play_sound, translate_play_sound};
pub use version_check_utils::VersionCheckUtils;
pub use web::{get_user_agent, url_encode, RemotePackMetadata, SrvRecord, WebError, WebResult};
pub use web_utils::WebUtils;
