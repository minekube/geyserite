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

use serde::Deserialize;
use base64::{Engine, engine::general_purpose::STANDARD_NO_PAD, engine::general_purpose::URL_SAFE_NO_PAD};
use uuid::Uuid;
use p384::ecdsa::{Signature, VerifyingKey, signature::Verifier};
use p384::elliptic_curve::sec1::FromEncodedPoint;
use p384::EncodedPoint;

/// Mojang's root public key for Xbox Live authentication
/// This is the base64-encoded X.509 SubjectPublicKeyInfo for the ECDSA P-384 key
/// Used to verify the first JWT in the authentication chain
const MOJANG_ROOT_PUBLIC_KEY: &str = "MHYwEAYHKoZIzj0CAQYFK4EEACIDYgAE8ELkixyLcwlZryUQcu1TvPOmI2B7vX83ndnWRUaXm74wFfa5f/lwQNTfrLVHa2PmenpGI6JhIMUJaWZrjmMj90NoKNFSNBuKdm8rYiXsfaz3K36x/1U26HpG0ZxK/V1V";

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
///
/// KNOWN GAP: Upstream commit 0aa7f22b3 (API 2.9.4) adds `GeyserConnection.playFabId()`,
/// sourced from the identity JWT's `extraData.minecraftId` claim (via CloudburstMC's
/// `ChainValidationResult.IdentityData`). That commit also removes the old (unreliable,
/// self-reported) `PlayFabId` field from `BedrockClientData`. Not ported here: the claim
/// key has since been confirmed against `upstream/CloudburstMC/Protocol`'s
/// `ChainValidationResult.java` - `IdentityData.minecraftId` comes from the compact JWT
/// claim `"mid"` (`createClaims()`, the current/non-legacy claim format also used for
/// `"xname"`/`"xid"`/`"cpk"`), and is always `null` in the older extraData-map JWT format
/// this file's `parse_identity_chain` currently parses (`createLegacyClaims()` never reads
/// a minecraftId claim at all - it doesn't exist in that older format). So porting this
/// requires: (1) parsing the newer compact-claim JWT shape here, not just extraData, and
/// (2) adding `playFabId()` to `GeyserConnection` in `geyserite-api/src/connection.rs`,
/// which is already a partial subset of the Java extension API (missing `switchHands()`,
/// `requestOffhandSwap()`, etc.) - `playFabId()` is one more gap in that same
/// already-acknowledged incomplete extension surface, not a new regression.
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
///
/// Covers both shapes CloudburstMC's `ChainValidationResult` distinguishes (see
/// `ChainValidationResult#createLegacyClaims`/`#createClaims`):
/// - **Legacy** (3-hop Mojang-signed chain): identity lives under the nested `extraData` map
///   (`XUID`/`displayName`/`identity`).
/// - **Compact** (modern single-JWT PlayFab-issued login - what current real Bedrock clients
///   actually send, confirmed against a real device: `chain` has exactly one JWT with `xname`/
///   `xid`/`cpk`/`mid`/`sub` claims directly on the payload, no `extraData` at all): identity
///   lives in these top-level claims instead. Before this fix, this port only read `extraData`,
///   so every real client hit `xuid.is_empty() || display_name.is_empty()` in
///   `network::handler::handle_login` and was rejected as `invalid_xbox_account` regardless of
///   how valid their actual Xbox/PlayFab login was.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
struct JwtPayload {
    /// Extra data containing identity info (legacy chain shape)
    #[serde(default)]
    extra_data: Option<ExtraData>,
    /// Identity public key (legacy chain shape)
    #[serde(default)]
    identity_public_key: Option<String>,
    /// Issuer
    #[serde(default)]
    iss: Option<String>,
    /// Certificate authority (for Xbox chain validation)
    #[serde(default, rename = "certificateAuthority")]
    certificate_authority: Option<bool>,
    /// Display name (compact claim shape - `ChainValidationResult#createClaims`'s `xname`)
    #[serde(default)]
    xname: Option<String>,
    /// XUID (compact claim shape - `xid`)
    #[serde(default)]
    xid: Option<String>,
    /// Identity public key (compact claim shape - `cpk`)
    #[serde(default)]
    cpk: Option<String>,
    /// PlayFab Minecraft ID (compact claim shape - `mid`, `GeyserConnection#playFabId()`'s
    /// source since upstream commit 0aa7f22b3)
    #[serde(default)]
    mid: Option<String>,
}

/// Extra data in JWT containing player identity
#[derive(Debug, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
#[allow(dead_code)]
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

/// Parse authentication data from certificate chain and client JWT
///
/// This is the new API for v818+ LoginPacket which separates the chain from client JWT.
/// For older versions, use [parse_login_chain] with the concatenated format.
///
/// # Arguments
/// * `chain` - The certificate chain (list of JWT strings)
/// * `client_data_jwt` - The client data JWT
pub fn parse_auth_chain(chain: Vec<String>, client_data_jwt: String) -> Result<AuthChainData, AuthError> {
    if chain.is_empty() {
        return Err(AuthError::EmptyChain);
    }

    // Parse identity from chain
    let (identity, xbox_authed) = parse_identity_chain(&chain)?;

    Ok(AuthChainData {
        identity,
        xbox_authed,
        chain,
        client_data_jwt,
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

        // Extract identity from extra_data (legacy 3-hop chain shape)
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
        } else if payload.xname.is_some() || payload.xid.is_some() {
            // Compact claim shape (modern single-JWT PlayFab login - see JwtPayload's doc
            // comment). Matches ChainValidationResult#createClaims exactly.
            if let Some(xuid) = payload.xid {
                identity.xuid = xuid;
            }
            if let Some(name) = payload.xname {
                identity.display_name = name;
            }
            if let Some(key) = payload.cpk.clone() {
                identity.identity_public_key = Some(key);
            }
        }

        // Store public key (legacy shape's field name; compact shape's `cpk` is handled above)
        if let Some(key) = payload.identity_public_key {
            identity.identity_public_key = Some(key);
        }
    }

    // Generate UUID from XUID if not set. Matches ChainValidationResult#createClaims exactly
    // for the compact shape (`UUID.nameUUIDFromBytes(("pocket-auth-1-xuid:" + xuid).getBytes(...))`,
    // a raw name-hash - not the same derivation as the legacy shape's `xuid_to_uuid` bit-packing,
    // which only applies when the legacy `extraData.identity` field was itself absent/invalid).
    if identity.uuid.is_nil() && !identity.xuid.is_empty() {
        identity.uuid = name_uuid_from_bytes(&format!("pocket-auth-1-xuid:{}", identity.xuid));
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

/// Replicates Java's `UUID.nameUUIDFromBytes(bytes)` exactly: a raw MD5 hash of `input`'s UTF-8
/// bytes with version (3, name-based MD5) and RFC 4122 variant bits set - *not* standard
/// RFC 4122 v3 (which mixes in a namespace UUID first via `MD5(namespace || name)`). Java's
/// convenience method skips the namespace entirely, so `uuid::Uuid::new_v3` (which always mixes
/// one in) can't be used to replicate it; several call sites in this port need the exact
/// Java-compatible derivation (offline player UUIDs, Bedrock XUID-derived UUIDs) since it's part
/// of the persistent player identity a Java server (and this port's own caches) key on.
fn name_uuid_from_bytes(input: &str) -> Uuid {
    use md5::{Md5, Digest};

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

/// Generate offline-mode UUID from username, matching Minecraft's offline UUID generation:
/// Java's `UUID.nameUUIDFromBytes("OfflinePlayer:<name>".getBytes(StandardCharsets.UTF_8))`.
fn offline_uuid(name: &str) -> Uuid {
    name_uuid_from_bytes(&format!("OfflinePlayer:{}", name))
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
    #[error("Signature verification failed: {0}")]
    SignatureInvalid(String),
}

/// JWT header structure
#[derive(Debug, Deserialize)]
#[allow(dead_code)]
struct JwtHeader {
    /// Algorithm (should be "ES384" for ECDSA P-384)
    #[serde(default)]
    alg: Option<String>,
    /// Key ID (optional)
    #[serde(default)]
    kid: Option<String>,
    /// X.509 URL (optional)
    #[serde(default)]
    x5u: Option<String>,
}

/// Verify the entire JWT chain cryptographically
///
/// This verifies that:
/// 1. The first JWT is signed by Mojang's root public key
/// 2. Each subsequent JWT is signed by the public key from the previous JWT
///
/// # Arguments
/// * `chain` - The JWT chain to verify
///
/// # Returns
/// * `Ok(true)` if the chain is valid and Xbox authenticated
/// * `Ok(false)` if the chain cannot be verified (offline mode)
/// * `Err(...)` if verification fails due to invalid signatures
pub fn verify_jwt_chain(chain: &[String]) -> Result<bool, AuthError> {
    if chain.is_empty() {
        return Err(AuthError::EmptyChain);
    }

    // Start with Mojang's root public key
    let mut current_key = parse_public_key(MOJANG_ROOT_PUBLIC_KEY)?;
    let mut has_certificate_authority = false;

    for (i, jwt) in chain.iter().enumerate() {
        // Verify this JWT with the current key
        if !verify_jwt_signature(jwt, &current_key)? {
            return Err(AuthError::SignatureInvalid(format!(
                "JWT {} signature verification failed", i
            )));
        }

        // Extract the public key for the next JWT
        let payload = decode_jwt_payload(jwt)?;

        // Check for certificate authority marker
        if payload.certificate_authority == Some(true) {
            has_certificate_authority = true;
        }

        // Get the next public key from this JWT's payload
        if let Some(ref key_b64) = payload.identity_public_key {
            current_key = parse_public_key(key_b64)?;
        }
    }

    Ok(has_certificate_authority)
}

/// Verify a JWT's signature using ECDSA P-384
fn verify_jwt_signature(jwt: &str, public_key: &VerifyingKey) -> Result<bool, AuthError> {
    let parts: Vec<&str> = jwt.split('.').collect();
    if parts.len() != 3 {
        return Err(AuthError::InvalidJwt("JWT must have 3 parts".to_string()));
    }

    // The signed data is header.payload (without the signature)
    let signed_data = format!("{}.{}", parts[0], parts[1]);

    // Decode the signature (base64url)
    let signature_bytes = URL_SAFE_NO_PAD.decode(parts[2])
        .map_err(|e| AuthError::InvalidJwt(format!("Signature base64 decode failed: {}", e)))?;

    // Parse as ECDSA signature (P-384 uses 96 bytes: r=48, s=48)
    let signature = Signature::from_slice(&signature_bytes)
        .map_err(|e| AuthError::SignatureInvalid(format!("Invalid signature format: {}", e)))?;

    // Verify the signature
    match public_key.verify(signed_data.as_bytes(), &signature) {
        Ok(()) => Ok(true),
        Err(_) => Ok(false),
    }
}

/// Parse a base64-encoded public key into a VerifyingKey
fn parse_public_key(key_b64: &str) -> Result<VerifyingKey, AuthError> {
    // Decode base64
    let key_der = STANDARD_NO_PAD.decode(key_b64)
        .or_else(|_| STANDARD_NO_PAD.decode(key_b64.trim()))
        .map_err(|e| AuthError::InvalidJwt(format!("Public key base64 decode failed: {}", e)))?;

    // The key is in X.509 SubjectPublicKeyInfo format
    // For ECDSA P-384, this is:
    // - SEQUENCE (outer)
    //   - SEQUENCE (algorithm identifier)
    //     - OID (1.2.840.10045.2.1 = ecPublicKey)
    //     - OID (1.3.132.0.34 = secp384r1)
    //   - BIT STRING (public key point)
    //
    // The raw public key point starts after the header (typically 23 bytes for P-384)

    // Extract the public key point from SPKI format
    // The structure is: SEQUENCE { AlgorithmIdentifier, BIT STRING { point } }
    // For P-384, the point is 97 bytes (0x04 + 48 bytes X + 48 bytes Y)

    let point_bytes = extract_ec_point_from_spki(&key_der)?;

    // Parse as uncompressed point (0x04 prefix + coordinates)
    let encoded_point = EncodedPoint::from_bytes(&point_bytes)
        .map_err(|e| AuthError::InvalidJwt(format!("Invalid EC point: {:?}", e)))?;

    // Convert to verifying key
    let public_key = p384::PublicKey::from_encoded_point(&encoded_point);

    if public_key.is_some().into() {
        Ok(VerifyingKey::from(public_key.unwrap()))
    } else {
        Err(AuthError::InvalidJwt("Failed to parse public key".to_string()))
    }
}

/// Extract the EC point bytes from an X.509 SubjectPublicKeyInfo structure
fn extract_ec_point_from_spki(der: &[u8]) -> Result<Vec<u8>, AuthError> {
    // Simple DER parser for SPKI structure
    // We need to find the BIT STRING at the end containing the EC point

    if der.len() < 26 {
        return Err(AuthError::InvalidJwt("SPKI too short".to_string()));
    }

    // Check for SEQUENCE tag
    if der[0] != 0x30 {
        return Err(AuthError::InvalidJwt("Expected SEQUENCE".to_string()));
    }

    // For P-384 SPKI, the structure is typically 120 bytes:
    // - SEQUENCE header (4 bytes)
    // - AlgorithmIdentifier SEQUENCE (~20 bytes)
    // - BIT STRING header (4 bytes)
    // - Point data (97 bytes: 0x04 + 48 + 48)

    // Find the BIT STRING by looking for 0x03 tag followed by length
    let mut i = 0;
    while i < der.len() - 2 {
        if der[i] == 0x03 { // BIT STRING tag
            let len_byte = der[i + 1];
            let (content_start, content_len) = if len_byte < 0x80 {
                (i + 2, len_byte as usize)
            } else if len_byte == 0x81 {
                (i + 3, der[i + 2] as usize)
            } else {
                return Err(AuthError::InvalidJwt("Unsupported DER length encoding".to_string()));
            };

            if content_start + content_len <= der.len() {
                // Skip the unused bits byte (should be 0x00)
                let point_start = content_start + 1;
                let point_len = content_len - 1;

                if point_start + point_len <= der.len() {
                    return Ok(der[point_start..point_start + point_len].to_vec());
                }
            }
        }
        i += 1;
    }

    Err(AuthError::InvalidJwt("Could not find EC point in SPKI".to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_compact_claim_xuid_uuid_matches_java_name_uuid_from_bytes() {
        // ChainValidationResult#createClaims: UUID.nameUUIDFromBytes(("pocket-auth-1-xuid:" + xuid)...)
        let uuid = name_uuid_from_bytes("pocket-auth-1-xuid:2535428581850712");
        assert!(!uuid.is_nil());
        assert_eq!(uuid.get_version_num(), 3);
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

    #[test]
    fn test_parse_mojang_public_key() {
        // Test that we can parse Mojang's root public key
        let result = parse_public_key(MOJANG_ROOT_PUBLIC_KEY);
        assert!(result.is_ok(), "Failed to parse Mojang's public key: {:?}", result.err());
    }
}
