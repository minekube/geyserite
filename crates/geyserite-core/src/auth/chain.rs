//! JWT chain parsing for Bedrock authentication
//!
//! Ported from: org/geysermc/geyser/session/auth/AuthData.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/auth/AuthData.java
//!
//! The login connection request contains a JSON structure with:
//! - "chain": An array of JWTs containing identity information
//! - Raw client data JWT appended separately
//!
//! Each JWT has header.payload.signature format where payload is base64-encoded JSON.

use serde::{Deserialize, Serialize};
use base64::{Engine, engine::general_purpose::STANDARD_NO_PAD};
use uuid::Uuid;

/// Parsed authentication chain data from LoginPacket
#[derive(Debug, Clone)]
pub struct AuthChainData {
    /// Player identity from the chain
    pub identity: IdentityData,
    /// Whether this is from Xbox Live (authenticated)
    pub xbox_authed: bool,
    /// Raw identity chain JWTs (for verification)
    pub chain: Vec<String>,
    /// Raw client data JWT
    pub client_data_jwt: String,
}

/// Player identity extracted from auth chain
#[derive(Debug, Clone, Default)]
pub struct IdentityData {
    /// Xbox User ID (XUID) - unique Xbox Live identifier
    pub xuid: String,
    /// Player's display name
    pub display_name: String,
    /// Player's UUID (derived from XUID or username)
    pub uuid: Uuid,
    /// Identity public key
    pub identity_public_key: Option<String>,
}

/// JWT payload structure for identity claims
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct JwtPayload {
    /// Extra data containing identity info
    #[serde(default)]
    extra_data: Option<ExtraData>,
    /// Identity public key
    #[serde(default)]
    identity_public_key: Option<String>,
    /// Issuer
    #[serde(default)]
    iss: Option<String>,
    /// Certificate authority (for Xbox chain validation)
    #[serde(default, rename = "certificateAuthority")]
    certificate_authority: Option<bool>,
}

/// Extra data in JWT containing player identity
#[derive(Debug, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
struct ExtraData {
    /// Xbox User ID
    #[serde(default, rename = "XUID")]
    xuid: Option<String>,
    /// Display name
    #[serde(default, rename = "displayName")]
    display_name: Option<String>,
    /// Identity (UUID string)
    #[serde(default)]
    identity: Option<String>,
    /// Title ID (for Xbox)
    #[serde(default, rename = "titleId")]
    title_id: Option<String>,
}

/// Connection request wrapper structure
#[derive(Debug, Deserialize)]
struct ConnectionRequest {
    /// Chain of JWTs
    chain: Vec<String>,
}

/// Parse the login connection request into authentication data
///
/// The connection request format is:
/// ```json
/// {
///   "chain": ["jwt1", "jwt2", "jwt3"]
/// }
/// ```
/// followed by the client data JWT.
pub fn parse_login_chain(connection_request: &str) -> Result<AuthChainData, AuthError> {
    // The connection request is: JSON object + raw JWT
    // We need to find where the JSON ends and the client JWT begins

    // First, try to parse as connection request
    let (chain_data, client_jwt) = split_connection_request(connection_request)?;

    let conn_req: ConnectionRequest = serde_json::from_str(&chain_data)
        .map_err(|e| AuthError::InvalidJson(format!("Failed to parse chain: {}", e)))?;

    if conn_req.chain.is_empty() {
        return Err(AuthError::EmptyChain);
    }

    // Parse identity from chain
    let (identity, xbox_authed) = parse_identity_chain(&conn_req.chain)?;

    Ok(AuthChainData {
        identity,
        xbox_authed,
        chain: conn_req.chain,
        client_data_jwt: client_jwt,
    })
}

/// Split the connection request into chain JSON and client data JWT
fn split_connection_request(data: &str) -> Result<(String, String), AuthError> {
    // The format is typically: 4-byte length + chain JSON + 4-byte length + client JWT
    // But in string form it may just be the JSON followed by the JWT

    // Try to find the end of the JSON object
    let mut brace_count = 0;
    let mut in_string = false;
    let mut escape_next = false;
    let mut json_end = 0;

    for (i, ch) in data.chars().enumerate() {
        if escape_next {
            escape_next = false;
            continue;
        }

        match ch {
            '\\' if in_string => escape_next = true,
            '"' => in_string = !in_string,
            '{' if !in_string => brace_count += 1,
            '}' if !in_string => {
                brace_count -= 1;
                if brace_count == 0 {
                    json_end = i + 1;
                    break;
                }
            }
            _ => {}
        }
    }

    if json_end == 0 {
        return Err(AuthError::InvalidJson("Could not find end of JSON".to_string()));
    }

    let chain_json = data[..json_end].to_string();
    let client_jwt = data[json_end..].trim().to_string();

    Ok((chain_json, client_jwt))
}

/// Parse identity information from the JWT chain
fn parse_identity_chain(chain: &[String]) -> Result<(IdentityData, bool), AuthError> {
    let mut identity = IdentityData::default();
    let mut xbox_authed = false;

    for jwt in chain {
        let payload = decode_jwt_payload(jwt)?;

        // Check for Xbox authentication marker
        if payload.certificate_authority == Some(true) {
            // This is the Mojang root certificate in the chain
            xbox_authed = true;
        }

        // Extract identity from extra_data
        if let Some(extra) = payload.extra_data {
            if let Some(xuid) = extra.xuid {
                identity.xuid = xuid;
            }
            if let Some(name) = extra.display_name {
                identity.display_name = name;
            }
            if let Some(id) = extra.identity {
                if let Ok(uuid) = Uuid::parse_str(&id) {
                    identity.uuid = uuid;
                }
            }
        }

        // Store public key
        if let Some(key) = payload.identity_public_key {
            identity.identity_public_key = Some(key);
        }
    }

    // Generate UUID from XUID if not set
    if identity.uuid.is_nil() && !identity.xuid.is_empty() {
        identity.uuid = xuid_to_uuid(&identity.xuid);
    }

    // Generate offline UUID from username if still not set
    if identity.uuid.is_nil() && !identity.display_name.is_empty() {
        identity.uuid = offline_uuid(&identity.display_name);
    }

    Ok((identity, xbox_authed))
}

/// Decode the payload portion of a JWT (without verification)
fn decode_jwt_payload(jwt: &str) -> Result<JwtPayload, AuthError> {
    let parts: Vec<&str> = jwt.split('.').collect();
    if parts.len() != 3 {
        return Err(AuthError::InvalidJwt("JWT must have 3 parts".to_string()));
    }

    // Decode payload (second part)
    let payload_bytes = STANDARD_NO_PAD.decode(parts[1])
        .map_err(|e| AuthError::InvalidJwt(format!("Base64 decode failed: {}", e)))?;

    let payload_str = String::from_utf8(payload_bytes)
        .map_err(|e| AuthError::InvalidJwt(format!("UTF8 decode failed: {}", e)))?;

    serde_json::from_str(&payload_str)
        .map_err(|e| AuthError::InvalidJwt(format!("JSON parse failed: {}", e)))
}

/// Convert Xbox User ID (XUID) to UUID
///
/// This creates a deterministic UUID from the XUID by using it as the lower 64 bits
fn xuid_to_uuid(xuid: &str) -> Uuid {
    // Parse XUID as number
    let xuid_num: u64 = xuid.parse().unwrap_or(0);

    // Create UUID with XUID as lower bits
    // Upper bits set to indicate Bedrock player
    let bytes = [
        0, 0, 0, 0, 0, 0, 0, 0, // Upper 64 bits (zeros)
        ((xuid_num >> 56) & 0xFF) as u8,
        ((xuid_num >> 48) & 0xFF) as u8,
        ((xuid_num >> 40) & 0xFF) as u8,
        ((xuid_num >> 32) & 0xFF) as u8,
        ((xuid_num >> 24) & 0xFF) as u8,
        ((xuid_num >> 16) & 0xFF) as u8,
        ((xuid_num >> 8) & 0xFF) as u8,
        (xuid_num & 0xFF) as u8,
    ];

    Uuid::from_bytes(bytes)
}

/// Generate offline-mode UUID from username
///
/// This matches Minecraft's offline UUID generation using Java's
/// `UUID.nameUUIDFromBytes("OfflinePlayer:<name>".getBytes(StandardCharsets.UTF_8))`
///
/// The algorithm:
/// 1. MD5 hash the string "OfflinePlayer:<name>"
/// 2. Set version bits to 3 (name-based MD5 UUID)
/// 3. Set variant bits to RFC 4122
fn offline_uuid(name: &str) -> Uuid {
    use md5::{Md5, Digest};

    // Hash "OfflinePlayer:<name>" with MD5
    let input = format!("OfflinePlayer:{}", name);
    let mut hasher = Md5::new();
    hasher.update(input.as_bytes());
    let mut md5_bytes: [u8; 16] = hasher.finalize().into();

    // Set version to 3 (name-based MD5 hash)
    // Clear bits 4-7 of byte 6, then set to 0011 (version 3)
    md5_bytes[6] = (md5_bytes[6] & 0x0f) | 0x30;

    // Set variant to RFC 4122
    // Clear bits 6-7 of byte 8, then set to 10 (RFC 4122 variant)
    md5_bytes[8] = (md5_bytes[8] & 0x3f) | 0x80;

    Uuid::from_bytes(md5_bytes)
}

/// Authentication errors
#[derive(Debug, thiserror::Error)]
pub enum AuthError {
    #[error("Invalid JSON: {0}")]
    InvalidJson(String),
    #[error("Invalid JWT: {0}")]
    InvalidJwt(String),
    #[error("Empty authentication chain")]
    EmptyChain,
    #[error("Xbox authentication failed: {0}")]
    XboxAuthFailed(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_xuid_to_uuid() {
        let uuid = xuid_to_uuid("2535428581850712");
        assert!(!uuid.is_nil());
    }

    #[test]
    fn test_minecraft_offline_uuid_steve() {
        // The expected UUID for "Steve" in Minecraft offline mode
        // Verified against Java: UUID.nameUUIDFromBytes(("OfflinePlayer:Steve").getBytes(UTF_8))
        let expected = Uuid::parse_str("5627dd98-e6be-3c21-b8a8-e92344183641").unwrap();
        let actual = offline_uuid("Steve");

        assert_eq!(
            actual, expected,
            "The generated UUID for 'Steve' did not match the Minecraft standard."
        );
    }

    #[test]
    fn test_case_sensitivity() {
        // Offline UUIDs are case-sensitive. "steve" (lowercase) must differ from "Steve".
        let uuid_steve = offline_uuid("Steve");
        let uuid_steve_lower = offline_uuid("steve");

        assert_ne!(
            uuid_steve, uuid_steve_lower,
            "Offline UUIDs should be case-sensitive."
        );
    }

    #[test]
    fn test_offline_uuid_deterministic() {
        let uuid1 = offline_uuid("TestPlayer");
        let uuid2 = offline_uuid("TestPlayer");
        assert_eq!(uuid1, uuid2); // Should be deterministic

        let uuid3 = offline_uuid("OtherPlayer");
        assert_ne!(uuid1, uuid3); // Different names = different UUIDs
    }
}
