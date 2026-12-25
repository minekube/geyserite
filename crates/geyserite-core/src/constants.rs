//! Global constants
//!
//! Ported from: org/geysermc/geyser/Constants.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/Constants.java

/// What this server calls itself
pub const NAME: &str = "Geyserite";

/// The websocket that converted skins before there was an api for it
pub const SKIN_CONVERT_LEGACY_WS_URI: &str = "wss://api.geysermc.org/ws?skin_convert=v1";

/// Where skins are submitted to be converted
pub const SKIN_CONVERT_URI: &str = "https://api.geysermc.org/skins/bedrock/v1/convert";

/// The websocket that tells when submitted skins have been converted
pub const SKIN_CONVERT_WATCH_URI: &str = "wss://api.geysermc.org/skins/bedrock/v1/convert/watch";

/// News API overview URL
pub const NEWS_OVERVIEW_URL: &str = "https://api.geysermc.org/v2/news/";

/// News project name
pub const NEWS_PROJECT_NAME: &str = "geyser";

/// Floodgate download location
pub const FLOODGATE_DOWNLOAD_LOCATION: &str = "https://geysermc.org/download#floodgate";

/// Geyser download location  
pub const GEYSER_DOWNLOAD_LOCATION: &str = "https://geysermc.org/download";

/// Saved auth chains filename
pub const SAVED_AUTH_CHAINS_FILE: &str = "saved-auth-chains.json";

/// Geyser custom namespace for custom items/blocks
pub const GEYSER_CUSTOM_NAMESPACE: &str = "geyser_custom";

/// Minecraft skin server URL
pub const MINECRAFT_SKIN_SERVER_URL: &str = "https://textures.minecraft.net/texture/";

/// bStats plugin ID
pub const BSTATS_ID: i32 = 5273;
