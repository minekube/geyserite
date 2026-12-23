//! Skin manager for building Bedrock skin packets
//!
//! Ported from: org/geysermc/geyser/skin/SkinManager.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/skin/SkinManager.java
//!
//! Handles building Bedrock player list entries and skin packets.
//!
//! KNOWN GAP: Upstream commit 635b4b8e4 ("Refactor: Texture payload parsing, resolve
//! UUIDs not loading in custom-skulls.yml, avoid re-parsing payloads (#6194)") refactors
//! `AvatarEntity`/`SkinManager`/`SkullCache`/`FakeHeadProvider` to parse a player's base64
//! texture payload once (`AvatarEntity.textures`, a resolved `Map<TextureType, Texture>`)
//! and reuse it everywhere, instead of re-decoding the raw payload string per call site.
//! This port still stores the raw `textures_property: Option<String>` and re-parses it in
//! `GameProfileData::from_textures_property` (skin/types.rs) at each of its call sites
//! (this file, skin/provider.rs, session/cache/skull_cache.rs, skin/skull_skin.rs,
//! skin/fake_head_provider.rs, entity/player.rs, entity/skull.rs,
//! translator/protocol/java/player_info_update.rs) - functionally equivalent (same bytes
//! produced), just redundant CPU work, not a correctness bug. The commit's other fix
//! (custom-skulls.yml `player-uuids` not loading due to SnakeYAML's camelCase-to-kebab-case
//! mangling of `playerUUIDs`) does not apply here: config/custom_skulls.rs already uses an
//! explicit `#[serde(rename = "player-uuids")]`, which can't hit that class of bug. Commit
//! 8aaec4944 ("Fix: Don't require signed textures...", `getTextures(true)` ->
//! `getTextures(false)`) is also moot here since this port has no signature-verification
//! gate on texture parsing to begin with. Left as a documented gap rather than force-ported:
//! doing the parse-once refactor properly touches ~9 files and the "getSkinId()" fallback
//! logic in AvatarEntity, which is more than a modest single-commit batch should absorb.

use uuid::Uuid;

use bedrock_protocol_rs::packet::{
    PlayerSkinPacket as BedrockPlayerSkinPacket,
    SerializedSkin as BedrockSerializedSkin,
    ImageData,
};

use super::provider::{skin_provider, BedrockSkinInfo};
use super::types::{Cape, GameProfileData, Skin, SkinData, SkinGeometry};
use crate::auth::ClientData;
use crate::session::GeyserSession;

/// Default geometry JSON for player skins
const DEFAULT_GEOMETRY: &str = include_str!("../../resources/bedrock/geometries/geo.json");

/// Skin manager for building skin packets
///
/// Handles skin caching, processing, and optional WebSocket upload
/// for Floodgate skin synchronization.
pub struct SkinManager {
    /// Whether the WebSocket uploader is enabled
    uploader_enabled: bool,
}

impl SkinManager {
    /// Create a new SkinManager without WebSocket uploader
    pub fn new() -> Self {
        Self {
            uploader_enabled: false,
        }
    }

    /// Create a new SkinManager with WebSocket uploader enabled
    pub fn with_uploader() -> Self {
        Self {
            uploader_enabled: true,
        }
    }

    /// Close the WebSocket uploader if it's running
    pub fn close_uploader(&self) {
        if self.uploader_enabled {
            // Would call FloodgateSkinUploader::close() if uploader field was stored.
            // Currently uploader_enabled is just a flag - uploader is separate.
            tracing::debug!("Closing skin uploader");
        }
    }

    /// Handle a player joining - processes their skin data
    ///
    /// Called when a Bedrock player completes login to store their skin.
    pub fn handle_player_join(
        &self,
        player_uuid: Uuid,
        username: &str,
        client_data: &ClientData,
        _chain_data: Option<String>,
        _client_data_jwt: Option<String>,
        _original_json: Option<String>,
    ) -> bool {
        let skin = &client_data.skin;

        // Store the Bedrock skin for later use
        Self::handle_bedrock_skin(
            player_uuid,
            &skin.skin_id,
            &skin.skin_data,
            &skin.cape_id,
            &skin.cape_data,
            skin.skin_resource_patch.as_bytes(),
            skin.geometry_data.as_bytes(),
            skin.persona_skin,
        );

        tracing::debug!(
            "Handled skin for player {}: skin_id={}, persona={}",
            crate::privacy::runtime_detail(username),
            crate::privacy::runtime_detail(&skin.skin_id),
            skin.persona_skin
        );

        true
    }

    /// Build a serialized skin for Bedrock
    ///
    /// Creates a SerializedSkin structure suitable for PlayerListPacket entries.
    pub fn build_serialized_skin(
        skin_id: &str,
        skin: &Skin,
        cape: &Cape,
        geometry: &SkinGeometry,
        game_version: &str,
    ) -> SerializedSkin {
        let geometry_data = if geometry.geometry_data().is_empty() {
            DEFAULT_GEOMETRY.to_string()
        } else {
            geometry.geometry_data().to_string()
        };

        SerializedSkin {
            skin_id: skin_id.to_string(),
            skin_resource_patch: geometry.geometry_name().to_string(),
            skin_data: skin.skin_data().to_vec(),
            skin_width: calculate_skin_width(skin.skin_data()),
            skin_height: calculate_skin_height(skin.skin_data()),
            cape_data: cape.cape_data().to_vec(),
            cape_width: if cape.cape_data().is_empty() { 0 } else { 64 },
            cape_height: if cape.cape_data().is_empty() { 0 } else { 32 },
            cape_id: cape.cape_id().to_string(),
            geometry_data,
            geometry_data_engine_version: game_version.to_string(),
            full_skin_id: skin_id.to_string(),
            premium: true,
            trusted: true,
        }
    }

    /// Build a player list entry from cached skin data
    ///
    /// Ported from: `SkinManager.buildEntryFromCachedSkin(GeyserSession, AvatarEntity)`.
    /// `color` is the name/locator-bar tint (pass `0xFFFFFFFF` - opaque white -
    /// to match Java's `.orElse(Color.WHITE)` default when there's no waypoint
    /// color for this player).
    pub fn build_cached_entry(
        session: &GeyserSession,
        player_uuid: Uuid,
        username: &str,
        geyser_id: u64,
        textures_property: Option<&str>,
        color: u32,
    ) -> PlayerListEntry {
        let provider = skin_provider();

        // Try to get skin data from textures property
        let profile_data = textures_property.and_then(GameProfileData::from_textures_property);

        let (skin, cape, geometry) = match profile_data {
            Some(data) => {
                let cached_skin = provider.get_cached_skin(&data.skin_url);
                let cached_cape = data.cape_url.as_ref().and_then(|url| provider.get_cached_cape(url));
                let geo = if data.is_alex {
                    SkinGeometry::slim()
                } else {
                    SkinGeometry::wide()
                };

                (cached_skin, cached_cape, geo)
            }
            None => (None, None, SkinGeometry::wide()),
        };

        // Fall back to defaults if needed
        let bedrock_info = get_bedrock_skin_info(session, player_uuid);
        let fallback = provider.determine_fallback_skin_data(player_uuid, bedrock_info);

        let has_own_skin = skin.is_some();
        let final_skin = skin.unwrap_or(fallback.skin);
        let final_cape = cape.unwrap_or(fallback.cape);
        let final_geometry = if has_own_skin { geometry } else { fallback.geometry };

        // Get XUID for Xbox profile pictures
        let xuid = get_player_xuid(session, player_uuid);

        // Bedrock expects to get its own UUID back for its own player, not the Java one
        let entry_uuid = if session.player_uuid() == player_uuid {
            session.tab_list_uuid()
        } else {
            player_uuid
        };

        // Get game version from client data or use default
        let game_version = session
            .client_data()
            .map(|cd| cd.game_version.clone())
            .unwrap_or_else(|| "1.21.0".to_string());

        let serialized_skin = Self::build_serialized_skin(
            final_skin.texture_url(),
            &final_skin,
            &final_cape,
            &final_geometry,
            &game_version,
        );

        PlayerListEntry {
            uuid: entry_uuid,
            name: username.to_string(),
            entity_id: geyser_id,
            skin: serialized_skin,
            xuid,
            platform_chat_id: String::new(),
            is_teacher: false,
            trusted_skin: true,
            color,
        }
    }

    /// Handle Bedrock client skin data
    ///
    /// Stores the skin/cape/geometry from a Bedrock player's login for later use.
    pub fn handle_bedrock_skin(
        player_uuid: Uuid,
        skin_id: &str,
        skin_data: &[u8],
        cape_id: &str,
        cape_data: &[u8],
        geometry_name: &[u8],
        geometry_data: &[u8],
        is_persona: bool,
    ) {
        let provider = skin_provider();

        // Only store non-persona skins that fit in Bedrock's size limits
        if skin_data.len() <= (128 * 128 * 4) && !is_persona {
            provider.store_bedrock_skin(skin_id.to_string(), skin_data.to_vec());
            provider.store_bedrock_geometry(
                player_uuid,
                geometry_name.to_vec(),
                geometry_data.to_vec(),
            );
        }

        if !cape_id.is_empty() {
            provider.store_bedrock_cape(cape_id.to_string(), cape_data.to_vec());
        }

        tracing::debug!(
            "Stored Bedrock skin for player {}: skin_id={}, cape_id={}, persona={}",
            crate::privacy::runtime_detail(&player_uuid),
            crate::privacy::runtime_detail(skin_id),
            crate::privacy::runtime_detail(cape_id),
            is_persona
        );
    }

    /// Request and send skin packet for a player entity
    pub async fn request_and_handle_skin(
        session: &GeyserSession,
        player_uuid: Uuid,
        _username: &str,
        _geyser_id: u64,
        textures_property: Option<&str>,
    ) -> Option<SkinData> {
        let provider = skin_provider();
        let bedrock_info = get_bedrock_skin_info(session, player_uuid);

        let skin_data = provider
            .request_skin_data(player_uuid, textures_property, bedrock_info)
            .await;

        // Get game version from client data
        let game_version = session
            .client_data()
            .map(|cd| cd.game_version.clone())
            .unwrap_or_else(|| "1.21.0".to_string());

        // Build the internal skin representation
        let internal_skin = Self::build_serialized_skin(
            skin_data.skin.texture_url(),
            &skin_data.skin,
            &skin_data.cape,
            &skin_data.geometry,
            &game_version,
        );

        // Convert to bedrock-protocol-rs types and send
        let bedrock_skin = convert_to_bedrock_skin(&internal_skin, &game_version);
        let bedrock_packet = BedrockPlayerSkinPacket {
            uuid: player_uuid,
            skin: bedrock_skin,
            new_skin_name: skin_data.skin.texture_url().to_string(),
            old_skin_name: String::new(),
            trusted_skin: true,
        };

        session.send_packet(&bedrock_packet);

        Some(skin_data)
    }

    /// Create an offline player UUID from username
    ///
    /// Uses UUID v3 (MD5 hash-based) with DNS namespace, matching Java's behavior.
    pub fn create_offline_player_uuid(username: &str) -> Uuid {
        let input = format!("OfflinePlayer:{}", username);
        Uuid::new_v3(&Uuid::NAMESPACE_DNS, input.as_bytes())
    }
}

impl Default for SkinManager {
    fn default() -> Self {
        Self::new()
    }
}

/// Calculate skin width from data length
fn calculate_skin_width(data: &[u8]) -> u32 {
    let pixels = data.len() / 4; // RGBA = 4 bytes per pixel
    match pixels {
        4096 => 64,
        2048 => 64,
        16384 => 128,
        8192 => 128,
        _ => 64, // Default
    }
}

/// Calculate skin height from data length
fn calculate_skin_height(data: &[u8]) -> u32 {
    let pixels = data.len() / 4;
    match pixels {
        4096 => 64,
        2048 => 32,
        16384 => 128,
        8192 => 64,
        _ => 64, // Default
    }
}

/// Get Bedrock skin info for fallback lookups.
///
/// For Bedrock players connected through this same server, returns their own skin/cape IDs so
/// `determine_fallback_skin_data` can look up their cached Bedrock textures instead of falling
/// back to a default skin.
///
/// Ported from: `SkinProvider.determineFallbackSkinData`'s `GeyserImpl.getInstance()
/// .connectionByUuid(uuid)` lookup (current upstream - not the older `SessionManager.getByUuid`
/// this function's doc previously cited, which no longer exists; `SessionManager` only exposes
/// `getSessions()` now, matched here by `SessionManager::get_session`). Only meaningful when the
/// remote Java server isn't online-mode: `uuid` is the Bedrock/Java player identity being
/// displayed, which only coincides with an active Bedrock session on this server when Java-side
/// identity isn't independently Xbox/Mojang-verified - matches Java's `authType() !=
/// AuthType.ONLINE` guard exactly.
fn get_bedrock_skin_info(_session: &GeyserSession, target_uuid: Uuid) -> Option<BedrockSkinInfo> {
    use crate::geyser::Geyser;
    use geyserite_api::AuthType;

    let geyser = Geyser::instance();
    if geyser.config().remote.auth_type == AuthType::Online {
        return None;
    }

    let target_session = geyser.session_manager().get_session(&target_uuid)?;
    let client_data = target_session.client_data()?;
    Some(BedrockSkinInfo {
        skin_id: client_data.skin.skin_id,
        cape_id: client_data.skin.cape_id,
    })
}

/// Get XUID for a player (for Xbox profile pictures)
fn get_player_xuid(session: &GeyserSession, player_uuid: Uuid) -> String {
    // If this is the session's own player, use their XUID
    if session.player_uuid() == player_uuid {
        return session.xuid().unwrap_or_default().to_string();
    }

    // For UUID version 0 (Bedrock players), extract XUID from least significant bits
    if player_uuid.get_version_num() == 0 {
        return ((player_uuid.as_u128() as u64) as i64).to_string();
    }

    String::new()
}

/// Convert internal SerializedSkin to bedrock-protocol-rs BedrockSerializedSkin
fn convert_to_bedrock_skin(skin: &SerializedSkin, game_version: &str) -> BedrockSerializedSkin {
    BedrockSerializedSkin {
        skin_id: skin.skin_id.clone(),
        play_fab_id: String::new(),
        skin_resource_patch: skin.skin_resource_patch.clone(),
        skin_data: ImageData::new(
            skin.skin_width as i32,
            skin.skin_height as i32,
            skin.skin_data.clone(),
        ),
        animations: Vec::new(),
        cape_data: ImageData::new(
            skin.cape_width as i32,
            skin.cape_height as i32,
            skin.cape_data.clone(),
        ),
        geometry_data: skin.geometry_data.clone(),
        geometry_data_engine_version: game_version.to_string(),
        animation_data: String::new(),
        premium: skin.premium,
        persona: false,
        cape_on_classic: false,
        primary_user: true,
        cape_id: skin.cape_id.clone(),
        full_skin_id: skin.full_skin_id.clone(),
        arm_size: String::from("wide"),
        skin_color: String::new(),
        persona_pieces: Vec::new(),
        tint_colors: Vec::new(),
        overriding_player_appearance: false,
    }
}

/// Serialized skin data for Bedrock
#[derive(Debug, Clone)]
pub struct SerializedSkin {
    /// Skin ID
    pub skin_id: String,
    /// Skin resource patch (geometry name JSON)
    pub skin_resource_patch: String,
    /// Raw skin image data (RGBA)
    pub skin_data: Vec<u8>,
    /// Skin width
    pub skin_width: u32,
    /// Skin height
    pub skin_height: u32,
    /// Cape image data (RGBA)
    pub cape_data: Vec<u8>,
    /// Cape width
    pub cape_width: u32,
    /// Cape height
    pub cape_height: u32,
    /// Cape ID
    pub cape_id: String,
    /// Geometry data JSON
    pub geometry_data: String,
    /// Geometry engine version
    pub geometry_data_engine_version: String,
    /// Full skin ID
    pub full_skin_id: String,
    /// Whether this is a premium skin
    pub premium: bool,
    /// Whether this is a trusted skin
    pub trusted: bool,
}

/// Player list entry for Bedrock
#[derive(Debug, Clone)]
pub struct PlayerListEntry {
    /// Player UUID
    pub uuid: Uuid,
    /// Player name
    pub name: String,
    /// Entity ID
    pub entity_id: u64,
    /// Serialized skin
    pub skin: SerializedSkin,
    /// Xbox User ID
    pub xuid: String,
    /// Platform chat ID
    pub platform_chat_id: String,
    /// Whether player is a teacher
    pub is_teacher: bool,
    /// Whether the skin is trusted
    pub trusted_skin: bool,
    /// Name/locator-bar tint color, as a fully-opaque ARGB value.
    ///
    /// Ported from: `PlayerListPacket.Entry.color` - `SkinManager.buildEntryFromCachedSkin`
    /// sets this to `session.getWaypointCache().getWaypointColor(playerEntity.uuid())
    /// .orElse(Color.WHITE)`, so a waypoint's tint (if any) is reflected on the
    /// player's regular tab-list entry too.
    pub color: u32,
}

/// Player skin packet for updating skins
#[derive(Debug, Clone)]
pub struct PlayerSkinPacket {
    /// Player UUID
    pub uuid: Uuid,
    /// Old skin name
    pub old_skin_name: String,
    /// New skin name
    pub new_skin_name: String,
    /// Serialized skin
    pub skin: SerializedSkin,
    /// Whether the skin is trusted
    pub trusted_skin: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_calculate_skin_dimensions() {
        // 64x64 skin
        let data_64x64 = vec![0u8; 64 * 64 * 4];
        assert_eq!(calculate_skin_width(&data_64x64), 64);
        assert_eq!(calculate_skin_height(&data_64x64), 64);

        // 128x128 skin
        let data_128x128 = vec![0u8; 128 * 128 * 4];
        assert_eq!(calculate_skin_width(&data_128x128), 128);
        assert_eq!(calculate_skin_height(&data_128x128), 128);

        // 64x32 cape
        let data_64x32 = vec![0u8; 64 * 32 * 4];
        assert_eq!(calculate_skin_width(&data_64x32), 64);
        assert_eq!(calculate_skin_height(&data_64x32), 32);
    }

    #[test]
    fn test_offline_player_uuid() {
        let uuid1 = SkinManager::create_offline_player_uuid("TestPlayer");
        let uuid2 = SkinManager::create_offline_player_uuid("TestPlayer");
        let uuid3 = SkinManager::create_offline_player_uuid("DifferentPlayer");

        // Same username should get same UUID
        assert_eq!(uuid1, uuid2);

        // Different username should get different UUID
        assert_ne!(uuid1, uuid3);
    }
}
