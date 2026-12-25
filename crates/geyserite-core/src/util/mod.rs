//! Utility functions and types
//!
//! Ported from: org/geysermc/geyser/util/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/util

pub mod asset_utils;
pub mod attribute;
pub mod block_entity_utils;
pub mod block_utils;
pub mod build_data;
pub mod chunk;
pub mod code_of_conduct;
pub mod color_utils;
pub mod cpu_utils;
pub mod cooldown_utils;
pub mod creative_category;
pub mod dimension;
pub mod entity_utils;
pub mod expiring_cache;
pub mod fraction;
pub mod interaction_result;
pub mod interactive_tag;
pub mod inventory_utils;
pub mod item_utils;
pub mod json_utils;
pub mod loopback_util;
pub mod login_encryption;
pub mod math;
pub mod metrics;
pub mod minecraft_key;
pub mod minecraft_version;
pub mod nbt_map;
pub mod news_handler;
pub mod news_item;
pub mod platform_type;
pub mod player_list_utils;
pub mod processor;
pub mod plugin_message_utils;
pub mod settings_utils;
pub mod sign;
pub mod sound;
pub mod statistics;
pub mod structure_block_utils;
pub mod system;
pub mod throwing_bi_consumer;
pub mod file_utils;
pub mod floodgate;
pub mod geyser_integrated_pack_util;
pub mod version_check_utils;
pub mod web;
pub mod web_utils;

pub use attribute::{calculate_value as calculate_attribute_value, Attribute, AttributeModifier, ModifierOperation};
pub use chunk::{index_yzx_to_xzy, index_xzy_to_yzx, block_position, square_to_circle, EMPTY_BIOME_DATA, EMPTY_CHUNK_SECTION_SIZE};
pub use color_utils::{Hsv, argb_alpha, argb_blue, argb_color, argb_green, argb_opaque, argb_red, distance as color_distance, mix_dyes, to_hsv};
pub use cooldown_utils::{clear_cooldown, set_cooldown_hit_time, tick_cooldown};
pub use creative_category::CreativeCategory;
pub use dimension::{java_to_bedrock, get_temporary_dimension, BEDROCK_FOG_HELL};
pub use inventory_utils::{MAGIC_VIRTUAL_INVENTORY_HACK, open_inventory, open_pending_inventory, close_inventory, update_cursor};
pub use json_utils::{from_bytes as json_from_bytes, from_stream as json_from_stream, parse_json, from_stream_typed as json_from_stream_typed};
pub use loopback_util::{needs_loopback, check_and_apply_loopback};
pub use math::{MathUtils, wrap_degrees, wrap_degrees_f32, clamp, clamp_f32, clamp_f64, constrain, floor, ceil, floor_div};
pub use metrics::Metrics;
pub use platform_type::PlatformType;
pub use player_list_utils::{batch_send_player_list_add, batch_send_player_list_remove};
pub use plugin_message_utils::{get_geyser_brand_data, send_message as send_plugin_message};
pub use settings_utils::{build_and_send_form as build_settings_form, handle_settings_response};
pub use sign::{get_character_width, get_sign_width_max, wrap_sign_text, SIGN_WIDTH_MAX, HANGING_SIGN_WIDTH_MAX};
pub use sound::{play_sound, translate_play_sound, to_sound_event};
pub use minecraft_key::MinecraftKey;
pub use interactive_tag::InteractiveTag;
pub use geyserite_api::TriState;
pub use login_encryption::{
    build_and_show_login_window,
    build_and_show_consent_window,
    build_and_show_token_expired_window,
    build_and_show_microsoft_code_window,
};
pub use fraction::Fraction;
pub use interaction_result::InteractionResult;
pub use minecraft_version::MinecraftVersion;
pub use news_handler::NewsHandler;
pub use version_check_utils::VersionCheckUtils;
pub use block_utils::{BlockUtils, BlockPos, Direction, get_clean_identifier, get_block_position_on_face, reciprocal, get_mining_speed_amplification, get_mining_fatigue_slowdown};
pub use cpu_utils::try_get_processor_name;
pub use web::{FormData, RemotePackMetadata, SrvRecord, WebError, WebResult, get_user_agent, url_encode};
pub use web_utils::WebUtils;
pub use file_utils::{FileError, FileUtils, load_json, load_json_file, write_json, read_to_string, read_to_bytes, ensure_dir};
pub use geyser_integrated_pack_util::{GeyserIntegratedPackUtil, INTEGRATED_PACK_UUID, OPTIONAL_PACK_UUID};
