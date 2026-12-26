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

use base64::{
    engine::general_purpose::{STANDARD, STANDARD_NO_PAD, URL_SAFE_NO_PAD},
    Engine,
};
use bedrock_protocol_rs::packet::AuthPayload;
use p384::ecdh::diffie_hellman;
use p384::ecdsa::{
    signature::{Signer, Verifier},
    Signature, SigningKey, VerifyingKey,
};
use p384::elliptic_curve::Generate;
use p384::pkcs8::{DecodePublicKey, EncodePublicKey};
use rand::{rngs::OsRng, RngCore};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

use super::validity::Validity;

/// `LoginLimits.MAX_JWT_HEADER_LENGTH`
const MAX_JWT_HEADER_LENGTH: usize = 4096;
/// How far this clock may be off from the one of Mojang, in seconds
const ALLOWED_CLOCK_SKEW: i64 = 60;

/// Mojang's root public key for Xbox Live authentication
/// This is the base64-encoded X.509 SubjectPublicKeyInfo for the ECDSA P-384 key
/// Used to verify the first JWT in the authentication chain
const MOJANG_ROOT_PUBLIC_KEY: &str = "MHYwEAYHKoZIzj0CAQYFK4EEACIDYgAECRXueJeTDqNRRgJi/vlRufByu/2G0i2Ebt6YMar5QX/R0DIIyrJMcUpruK4QveTfJSTp3Shlq4Gk34cD/4GUWwkv0DVuzeuB+tXija7HBxii03NHDbPAD0AKnLr2wdAp";

/// The plaintext ServerToClientHandshake JWT and the AES key it establishes.
pub struct BedrockHandshake {
    pub jwt: String,
    pub encryption_key: [u8; 32],
}

/// Parsed authentication chain data from LoginPacket
#[derive(Debug, Clone)]
pub struct AuthChainData {
    /// The concrete v818+ wire payload that supplied these claims.  Cloudburst deliberately
    /// gives CertificateChainPayload and TokenPayload different validation/identity paths;
    /// keeping this fact prevents a token from being shape-sniffed into a legacy chain.
    pub payload_kind: AuthPayloadKind,
    /// Player identity from the chain
    pub identity: IdentityData,
    /// Whether this is from Xbox Live (authenticated)
    pub xbox_authed: bool,
    /// Raw identity chain JWTs (for verification)
    pub chain: Vec<String>,
    /// Raw identity token, if there is one instead of a chain
    pub token: Option<String>,
    /// Raw client data JWT
    pub client_data_jwt: String,
}

/// Concrete Bedrock login payload kind, retained from decoding through identity parsing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthPayloadKind {
    CertificateChain,
    Token,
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
    /// Certificate chains don't have it
    pub play_fab_id: Option<String>,
}

/// JWT payload structure for identity claims
///
/// Holds both Cloudburst claim families so they can be decoded strictly by their decoded wire
/// payload class: CertificateChainPayload uses legacy `extraData`; TokenPayload uses compact
/// `xname`/`xid`/`cpk` claims. The parser never chooses a family by shape alone.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
#[expect(dead_code, reason = "all claims of a login are named here")]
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
#[expect(dead_code, reason = "all claims of a login are named here")]
struct ExtraData {
    /// Xbox User ID
    #[serde(default, rename = "XUID")]
    xuid: Option<String>,
    /// Display name
    #[serde(default, rename = "displayName")]
    display_name: Option<String>,
    /// Identity (UUID string)
    // `extraData` uses uppercase XUID but the legacy identity key is camelCase/lowercase.
    // Do not let the struct-level XUID rename rule turn this into `IDENTITY`.
    #[serde(default, rename = "identity")]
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
        .map_err(|e| AuthError::InvalidJson(format!("Failed to parse chain: {e}")))?;

    if conn_req.chain.is_empty() {
        return Err(AuthError::EmptyChain);
    }

    // Parse identity from chain
    let identity = parse_legacy_certificate_identity(&conn_req.chain)?;

    Ok(AuthChainData {
        payload_kind: AuthPayloadKind::CertificateChain,
        identity,
        xbox_authed: false,
        chain: conn_req.chain,
        token: None,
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
pub fn parse_auth_chain(
    chain: Vec<String>,
    client_data_jwt: String,
) -> Result<AuthChainData, AuthError> {
    if chain.is_empty() {
        return Err(AuthError::EmptyChain);
    }

    // Parse identity from chain
    let identity = parse_legacy_certificate_identity(&chain)?;

    Ok(AuthChainData {
        payload_kind: AuthPayloadKind::CertificateChain,
        identity,
        xbox_authed: false,
        chain,
        token: None,
        client_data_jwt,
    })
}

/// Parse v818+ authentication while preserving the decoded Cloudburst payload class.
///
/// Certificate chains carry Cloudburst's legacy `extraData` identity claims. Token payloads
/// are validated as jose JWT claims and use the compact `xname`/`xid`/`cpk` identity shape.
/// Do not infer this from a JSON shape: a valid-looking claim family in the wrong payload type
/// is rejected before any identity or client-data verification key is selected.
pub fn parse_auth_payload(
    payload: &AuthPayload,
    client_data_jwt: String,
) -> Result<AuthChainData, AuthError> {
    match payload {
        AuthPayload::CertificateChain { chain, .. } => {
            if chain.is_empty() {
                return Err(AuthError::EmptyChain);
            }
            Ok(AuthChainData {
                payload_kind: AuthPayloadKind::CertificateChain,
                identity: parse_legacy_certificate_identity(chain)?,
                chain: chain.clone(),
                token: None,
                client_data_jwt,
                xbox_authed: false,
            })
        }
        AuthPayload::Token { token, .. } => Ok(AuthChainData {
            payload_kind: AuthPayloadKind::Token,
            identity: parse_compact_token_identity(token)?,
            chain: Vec::new(),
            token: Some(token.clone()),
            client_data_jwt,
            xbox_authed: false,
        }),
    }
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

    for (i, ch) in data.char_indices() {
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
        return Err(AuthError::InvalidJson(
            "Could not find end of JSON".to_string(),
        ));
    }

    let chain_json = data[..json_end].to_string();
    let client_jwt = data[json_end..].trim().to_string();

    Ok((chain_json, client_jwt))
}

/// Parse the final CertificateChainPayload certificate exactly as Cloudburst's
/// `ChainValidationResult#createLegacyClaims` does. Certificate identity is always legacy;
/// accepting compact token claims here would erase the payload boundary after decoding.
fn parse_legacy_certificate_identity(chain: &[String]) -> Result<IdentityData, AuthError> {
    // Cloudburst's ChainValidationResult creates the connection identity from the final,
    // verified certificate payload. Never merge claims across hops: an earlier untrusted
    // certificate must not be able to supply a name, XUID, or client-data verification key.
    let payload = decode_jwt_payload(chain.last().ok_or(AuthError::EmptyChain)?)?;
    if payload.xname.is_some()
        || payload.xid.is_some()
        || payload.cpk.is_some()
        || payload.mid.is_some()
    {
        return Err(AuthError::InvalidJwt(
            "compact token claims are not valid in CertificateChainPayload".to_owned(),
        ));
    }
    let extra = payload.extra_data.ok_or_else(|| {
        AuthError::InvalidJwt("CertificateChainPayload is missing legacy extraData".to_owned())
    })?;
    let xuid = extra
        .xuid
        .ok_or_else(|| AuthError::InvalidJwt("legacy extraData.XUID is missing".to_owned()))?;
    let display_name = extra.display_name.ok_or_else(|| {
        AuthError::InvalidJwt("legacy extraData.displayName is missing".to_owned())
    })?;
    let id = extra.identity.ok_or_else(|| {
        AuthError::InvalidJwt("legacy extraData.identity UUID is missing".to_owned())
    })?;
    let uuid = Uuid::parse_str(&id).map_err(|_| {
        AuthError::InvalidJwt("legacy extraData.identity UUID is invalid".to_owned())
    })?;
    let identity_public_key = payload
        .identity_public_key
        .ok_or_else(|| AuthError::InvalidJwt("legacy identityPublicKey is missing".to_owned()))?;
    Ok(IdentityData {
        xuid,
        display_name,
        uuid,
        identity_public_key: Some(identity_public_key),
        play_fab_id: None,
    })
}

/// Parse a TokenPayload with Cloudburst's `ChainValidationResult#createClaims` compact schema.
/// Signature/expiry validation is intentionally separate: TokenPayload validation chooses the
/// relevant jose consumer first, and this function only consumes its payload-kind-specific
/// identity claims.
fn parse_compact_token_identity(token: &str) -> Result<IdentityData, AuthError> {
    let payload = decode_jwt_payload(token)?;
    if payload.extra_data.is_some() || payload.identity_public_key.is_some() {
        return Err(AuthError::InvalidJwt(
            "legacy certificate claims are not valid in TokenPayload".to_owned(),
        ));
    }
    let xuid = payload
        .xid
        .ok_or_else(|| AuthError::InvalidJwt("TokenPayload is missing compact xid".to_owned()))?;
    let display_name = payload
        .xname
        .ok_or_else(|| AuthError::InvalidJwt("TokenPayload is missing compact xname".to_owned()))?;
    let identity_public_key = payload
        .cpk
        .ok_or_else(|| AuthError::InvalidJwt("TokenPayload is missing compact cpk".to_owned()))?;
    Ok(IdentityData {
        uuid: name_uuid_from_bytes(&format!("pocket-auth-1-xuid:{xuid}")),
        xuid,
        display_name,
        identity_public_key: Some(identity_public_key),
        play_fab_id: payload.mid,
    })
}

/// Decode the payload portion of a JWT (without verification)
fn decode_jwt_payload(jwt: &str) -> Result<JwtPayload, AuthError> {
    decode_jwt_claims(jwt)
}

fn decode_jwt_claims<T: DeserializeOwned>(jwt: &str) -> Result<T, AuthError> {
    let parts: Vec<&str> = jwt.split('.').collect();
    if parts.len() != 3 {
        return Err(AuthError::InvalidJwt("JWT must have 3 parts".to_string()));
    }

    // Decode payload (second part)
    let payload_bytes = URL_SAFE_NO_PAD
        .decode(parts[1])
        .map_err(|e| AuthError::InvalidJwt(format!("Base64 decode failed: {e}")))?;

    let payload_str = String::from_utf8(payload_bytes)
        .map_err(|e| AuthError::InvalidJwt(format!("UTF8 decode failed: {e}")))?;

    serde_json::from_str(&payload_str)
        .map_err(|e| AuthError::InvalidJwt(format!("JSON parse failed: {e}")))
}

/// Replicates Java's `UUID.nameUUIDFromBytes(bytes)` exactly: a raw MD5 hash of `input`'s UTF-8
/// bytes with version (3, name-based MD5) and RFC 4122 variant bits set - *not* standard
/// RFC 4122 v3 (which mixes in a namespace UUID first via `MD5(namespace || name)`). Java's
/// convenience method skips the namespace entirely, so `uuid::Uuid::new_v3` (which always mixes
/// one in) can't be used to replicate it; several call sites in this port need the exact
/// Java-compatible derivation (offline player UUIDs, Bedrock XUID-derived UUIDs) since it's part
/// of the persistent player identity a Java server (and this port's own caches) key on.
pub(crate) fn name_uuid_from_bytes(input: &str) -> Uuid {
    use md5::{Digest, Md5};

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
pub(crate) fn offline_uuid(name: &str) -> Uuid {
    name_uuid_from_bytes(&format!("OfflinePlayer:{name}"))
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

/// Verify `client_data_jwt` with the already validated identity key from the certificate chain.
/// Cloudburst rejects the connection when this JWS validation fails, independently of the
/// `validate-bedrock-login` configuration switch.
pub fn verify_client_data_jwt(jwt: &str, identity_public_key: &str) -> Result<(), AuthError> {
    // `LoginLimits.checkJwtHeader`: real ones are about 250 characters
    if jwt.find('.').is_some_and(|end| end > MAX_JWT_HEADER_LENGTH) {
        return Err(AuthError::InvalidJwt("the header of the client data is too long".to_owned()));
    }
    let key = parse_public_key(identity_public_key)?;
    if verify_jwt_signature(jwt, &key)? {
        Ok(())
    } else {
        Err(AuthError::SignatureInvalid(
            "client data JWT signature verification failed".to_owned(),
        ))
    }
}

/// Port of Cloudburst `EncryptionUtils#createHandshakeJwt` and `getSecretKey`.
pub fn create_encryption_handshake(
    identity_public_key: &str,
) -> Result<BedrockHandshake, AuthError> {
    let identity_key = parse_ec_public_key(identity_public_key)?;
    let server_secret = p384::SecretKey::generate();
    let server_public = server_secret.public_key();
    let public_der = server_public.to_public_key_der().map_err(|e| {
        AuthError::InvalidJwt(format!("server public key DER encoding failed: {e}"))
    })?;
    let mut salt = [0u8; 16];
    OsRng.fill_bytes(&mut salt);

    #[derive(Serialize)]
    struct HandshakeHeader<'a> {
        alg: &'a str,
        x5u: String,
    }
    #[derive(Serialize)]
    struct HandshakePayload {
        salt: String,
    }
    let header = HandshakeHeader {
        alg: "ES384",
        x5u: STANDARD.encode(public_der.as_bytes()),
    };
    let payload = HandshakePayload {
        salt: STANDARD.encode(salt),
    };
    let header =
        URL_SAFE_NO_PAD.encode(serde_json::to_vec(&header).expect("serializable handshake header"));
    let payload = URL_SAFE_NO_PAD
        .encode(serde_json::to_vec(&payload).expect("serializable handshake payload"));
    let signed = format!("{header}.{payload}");
    let signing_key = SigningKey::from(&server_secret);
    let signature: Signature = signing_key.sign(signed.as_bytes());
    let jwt = format!("{signed}.{}", URL_SAFE_NO_PAD.encode(signature.to_bytes()));

    let shared = diffie_hellman(server_secret.to_nonzero_scalar(), identity_key.as_affine());
    let mut digest = Sha256::new();
    digest.update(salt);
    digest.update(shared.raw_secret_bytes());
    let encryption_key: [u8; 32] = digest.finalize().into();
    Ok(BedrockHandshake {
        jwt,
        encryption_key,
    })
}

/// JWT header structure
#[derive(Debug, Deserialize)]
#[expect(dead_code, reason = "all claims of a login are named here")]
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
/// 3. What Mojang signed is valid at this time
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

    // Cloudburst accepts a single certificate as unsigned (offline/proxied) and validates
    // exactly three certificate hops for an authenticated Bedrock certificate chain.
    if chain.len() == 1 {
        decode_jwt_payload(&chain[0])?;
        return Ok(false);
    }
    if chain.len() != 3 {
        return Err(AuthError::SignatureInvalid(
            "certificate chain must contain one or three JWTs".to_owned(),
        ));
    }
    verify_jwt_chain_with_root(chain, &parse_public_key(MOJANG_ROOT_PUBLIC_KEY)?, unix_seconds()?)
}

/// Validate the SELF_SIGNED TokenPayload boundary.
///
/// Cloudburst's `OFFLINE_CONSUMER` checks neither the signature nor any date, as it has
/// `setSkipAllValidators`. The client signs this token itself, so its dates prove nothing. We
/// deliberately require a structurally valid ES384 compact JWS with a non-empty signature segment
/// before accepting an unsigned token. This is a *stricter security policy* than jose4j's
/// skip-signature consumer, not a claim of byte-for-byte jose4j parity.
/// FULL TokenPayloads are validated separately against the discovered Microsoft JWKS.
pub fn validate_self_signed_token(token: &str) -> Result<(), AuthError> {
    let parts: Vec<&str> = token.split('.').collect();
    if parts.len() != 3 || parts.iter().any(|part| part.is_empty()) {
        return Err(AuthError::InvalidJwt(
            "SELF_SIGNED token must be a non-empty compact JWS".to_owned(),
        ));
    }
    let header_bytes = URL_SAFE_NO_PAD.decode(parts[0]).map_err(|error| {
        AuthError::InvalidJwt(format!("SELF_SIGNED header base64 decode failed: {error}"))
    })?;
    let header: serde_json::Value = serde_json::from_slice(&header_bytes).map_err(|error| {
        AuthError::InvalidJwt(format!("SELF_SIGNED header JSON parse failed: {error}"))
    })?;
    let algorithm = header
        .get("alg")
        .and_then(serde_json::Value::as_str)
        .filter(|algorithm| !algorithm.is_empty())
        .ok_or_else(|| AuthError::InvalidJwt("SELF_SIGNED token is missing JOSE alg".to_owned()))?;
    if algorithm != "ES384" {
        return Err(AuthError::InvalidJwt(
            "SELF_SIGNED token must use ES384".to_owned(),
        ));
    }
    URL_SAFE_NO_PAD.decode(parts[2]).map_err(|error| {
        AuthError::InvalidJwt(format!(
            "SELF_SIGNED signature base64 decode failed: {error}"
        ))
    })?;
    let payload_bytes = URL_SAFE_NO_PAD
        .decode(parts[1])
        .map_err(|error| AuthError::InvalidJwt(format!("Base64 decode failed: {error}")))?;
    serde_json::from_slice::<serde_json::Map<String, serde_json::Value>>(&payload_bytes)
        .map_err(|error| AuthError::InvalidJwt(format!("JSON parse failed: {error}")))?;
    Ok(())
}

fn unix_seconds() -> Result<u64, AuthError> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|time| time.as_secs())
        .map_err(|error| AuthError::InvalidJwt(format!("system clock before Unix epoch: {error}")))
}

fn verify_jwt_chain_with_root(
    chain: &[String],
    mojang_root: &VerifyingKey,
    now: u64,
) -> Result<bool, AuthError> {
    let mut current_key: Option<VerifyingKey> = None;
    for (index, jwt) in chain.iter().enumerate() {
        let header = decode_jwt_header(jwt)?;
        let x5u = header
            .x5u
            .ok_or_else(|| AuthError::InvalidJwt("certificate JWT is missing x5u".to_owned()))?;
        let header_key = parse_public_key(&x5u)?;
        if let Some(previous) = &current_key {
            if previous.to_sec1_point(false).as_bytes()
                != header_key.to_sec1_point(false).as_bytes()
            {
                return Err(AuthError::SignatureInvalid(format!(
                    "certificate JWT {index} x5u does not continue the chain"
                )));
            }
        }
        if !verify_jwt_signature(jwt, &header_key)? {
            return Err(AuthError::SignatureInvalid(format!(
                "certificate JWT {index} signature verification failed"
            )));
        }
        // Cloudburst verifies the second certificate's signing key against Mojang's pinned
        // root. The JWT's identityPublicKey is the key for the *next* certificate/client data.
        if index == 1
            && header_key.to_sec1_point(false).as_bytes()
                != mojang_root.to_sec1_point(false).as_bytes()
        {
            return Err(AuthError::SignatureInvalid(
                "certificate chain does not terminate at Mojang's root key".to_owned(),
            ));
        }
        // The client signs the first one itself, so its dates are worth nothing
        if index > 0 && !decode_jwt_claims::<Validity>(jwt)?.holds(now, ALLOWED_CLOCK_SKEW) {
            return Err(AuthError::InvalidJwt(format!(
                "certificate JWT {index} is expired or not yet valid"
            )));
        }
        let payload = decode_jwt_payload(jwt)?;
        let next = payload.identity_public_key.ok_or_else(|| {
            AuthError::InvalidJwt(format!(
                "certificate JWT {index} is missing identityPublicKey"
            ))
        })?;
        current_key = Some(parse_public_key(&next)?);
    }
    Ok(true)
}

/// Verify a JWT's signature using ECDSA P-384
fn verify_jwt_signature(jwt: &str, public_key: &VerifyingKey) -> Result<bool, AuthError> {
    let parts: Vec<&str> = jwt.split('.').collect();
    if parts.len() != 3 {
        return Err(AuthError::InvalidJwt("JWT must have 3 parts".to_string()));
    }

    let header = decode_jwt_header(jwt)?;
    if header.alg.as_deref() != Some("ES384") {
        return Err(AuthError::SignatureInvalid(
            "JWT algorithm must be ES384".to_owned(),
        ));
    }

    // The signed data is header.payload (without the signature)
    let signed_data = format!("{}.{}", parts[0], parts[1]);

    // Decode the signature (base64url)
    let signature_bytes = URL_SAFE_NO_PAD
        .decode(parts[2])
        .map_err(|e| AuthError::InvalidJwt(format!("Signature base64 decode failed: {e}")))?;

    // Parse as ECDSA signature (P-384 uses 96 bytes: r=48, s=48)
    let signature = Signature::from_slice(&signature_bytes)
        .map_err(|e| AuthError::SignatureInvalid(format!("Invalid signature format: {e}")))?;

    // Verify the signature
    match public_key.verify(signed_data.as_bytes(), &signature) {
        Ok(()) => Ok(true),
        Err(_) => Ok(false),
    }
}

fn decode_jwt_header(jwt: &str) -> Result<JwtHeader, AuthError> {
    let header = jwt
        .split('.')
        .next()
        .ok_or_else(|| AuthError::InvalidJwt("JWT is missing a header".to_owned()))?;
    let bytes = URL_SAFE_NO_PAD
        .decode(header)
        .map_err(|e| AuthError::InvalidJwt(format!("header base64 decode failed: {e}")))?;
    serde_json::from_slice(&bytes)
        .map_err(|e| AuthError::InvalidJwt(format!("header JSON parse failed: {e}")))
}

/// Parse a base64-encoded public key into a VerifyingKey
fn parse_public_key(key_b64: &str) -> Result<VerifyingKey, AuthError> {
    Ok(VerifyingKey::from(parse_ec_public_key(key_b64)?))
}

fn parse_ec_public_key(key_b64: &str) -> Result<p384::PublicKey, AuthError> {
    // Decode base64
    let key_der = STANDARD_NO_PAD
        .decode(key_b64)
        .or_else(|_| STANDARD_NO_PAD.decode(key_b64.trim()))
        .map_err(|e| AuthError::InvalidJwt(format!("Public key base64 decode failed: {e}")))?;

    p384::PublicKey::from_public_key_der(&key_der)
        .map_err(|_| AuthError::InvalidJwt("Invalid P-384 SubjectPublicKeyInfo key".to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_name_that_is_not_ascii_splits_a_login_too() {
        let split = split_connection_request(r#"{"name":"äöü"}jwt"#).unwrap();
        assert_eq!(split, (r#"{"name":"äöü"}"#.to_owned(), "jwt".to_owned()));
    }

    fn public_key_b64(key: &SigningKey) -> String {
        let public = p384::PublicKey::from_sec1_bytes(
            key.verifying_key().to_sec1_point(false).as_bytes(),
        )
        .unwrap();
        STANDARD.encode(public.to_public_key_der().unwrap().as_bytes())
    }

    fn signed_jwt(
        key: &SigningKey,
        header: serde_json::Value,
        payload: serde_json::Value,
    ) -> String {
        let header = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&header).unwrap());
        let payload = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&payload).unwrap());
        let signed = format!("{header}.{payload}");
        let signature: Signature = key.sign(signed.as_bytes());
        format!("{signed}.{}", URL_SAFE_NO_PAD.encode(signature.to_bytes()))
    }

    #[test]
    fn compact_claims_keep_the_client_data_verification_key() {
        let client = SigningKey::generate();
        let client_key = public_key_b64(&client);
        let certificate = signed_jwt(
            &client,
            serde_json::json!({"alg": "ES384", "x5u": client_key}),
            serde_json::json!({"xname": "CompactPlayer", "xid": "2535428581850712", "cpk": public_key_b64(&client), "mid": "PLAYFAB"}),
        );
        let client_data = signed_jwt(
            &client,
            serde_json::json!({"alg": "ES384"}),
            serde_json::json!({"DeviceOS": 1}),
        );
        let parsed = parse_auth_payload(
            &AuthPayload::Token {
                token: certificate,
                auth_type: bedrock_protocol_rs::packet::AuthType::SelfSigned,
            },
            client_data.clone(),
        )
        .unwrap();
        assert_eq!(parsed.payload_kind, AuthPayloadKind::Token);
        assert_eq!(parsed.identity.display_name, "CompactPlayer");
        assert_eq!(parsed.identity.play_fab_id.as_deref(), Some("PLAYFAB"));
        verify_client_data_jwt(
            &client_data,
            parsed.identity.identity_public_key.as_deref().unwrap(),
        )
        .unwrap();
    }

    #[test]
    fn identity_is_taken_only_from_the_final_certificate_payload() {
        let key = SigningKey::generate();
        let first = signed_jwt(
            &key,
            serde_json::json!({"alg": "ES384", "x5u": public_key_b64(&key)}),
            serde_json::json!({"extraData": {"XUID": "1", "displayName": "untrusted-earlier-name", "identity": "00000000-0000-0000-0000-000000000001"}, "identityPublicKey": public_key_b64(&key)}),
        );
        let final_jwt = signed_jwt(
            &key,
            serde_json::json!({"alg": "ES384", "x5u": public_key_b64(&key)}),
            serde_json::json!({"extraData": {"XUID": "2", "displayName": "final-name", "identity": "00000000-0000-0000-0000-000000000002"}, "identityPublicKey": public_key_b64(&key)}),
        );
        let identity = parse_legacy_certificate_identity(&[first, final_jwt]).unwrap();
        assert_eq!(identity.display_name, "final-name");
        assert_eq!(identity.xuid, "2");
    }

    #[test]
    fn unverified_certificate_authority_claim_does_not_mark_xbox_authenticated() {
        let key = SigningKey::generate();
        let certificate = signed_jwt(
            &key,
            serde_json::json!({"alg": "ES384", "x5u": public_key_b64(&key)}),
            serde_json::json!({"certificateAuthority": true, "extraData": {"XUID": "1", "displayName": "claim-spoof", "identity": "00000000-0000-0000-0000-000000000001"}, "identityPublicKey": public_key_b64(&key)}),
        );
        assert!(
            !parse_auth_chain(vec![certificate], "client-data".to_owned())
                .unwrap()
                .xbox_authed
        );
    }

    #[test]
    fn a_self_signed_token_needs_the_right_form_but_no_date() {
        for claims in [r#"{"exp":100}"#, r#"{"exp":"soon"}"#, "{}"] {
            let parts = [r#"{"alg":"ES384"}"#, claims, "not verified"].map(|part| URL_SAFE_NO_PAD.encode(part));
            validate_self_signed_token(&parts.join(".")).unwrap();
        }
        let (es384, hs256) = ("eyJhbGciOiJFUzM4NCJ9", "eyJhbGciOiJIUzI1NiJ9");
        let unsigned = format!("{es384}.e30.");
        let wrong_algorithm = format!("{hs256}.e30.c2ln");
        for token in ["header.e30.signature", "e30.e30.c2ln", &wrong_algorithm, &unsigned] {
            assert!(validate_self_signed_token(token).is_err(), "{token}");
        }
    }

    #[test]
    fn legacy_identity_uuid_is_required_and_strict() {
        let key = SigningKey::generate();
        for identity in [serde_json::Value::Null, serde_json::json!("not-a-uuid")] {
            let mut extra = serde_json::json!({"XUID": "1", "displayName": "legacy"});
            if !identity.is_null() {
                extra["identity"] = identity;
            }
            let certificate = signed_jwt(
                &key,
                serde_json::json!({"alg": "ES384", "x5u": public_key_b64(&key)}),
                serde_json::json!({"extraData": extra, "identityPublicKey": public_key_b64(&key)}),
            );
            assert!(parse_auth_chain(vec![certificate], "client-data".to_owned()).is_err());
        }
    }

    #[test]
    fn legacy_lowercase_identity_uuid_is_preserved() {
        let key = SigningKey::generate();
        let uuid = "adfcf5ca-206c-404a-aec4-f59fff264c9b";
        let certificate = signed_jwt(
            &key,
            serde_json::json!({"alg": "ES384", "x5u": public_key_b64(&key)}),
            serde_json::json!({"extraData": {"XUID": "0", "displayName": "offline", "identity": uuid}, "identityPublicKey": public_key_b64(&key)}),
        );
        let parsed = parse_auth_chain(vec![certificate], "client-data".to_owned()).unwrap();
        assert_eq!(parsed.identity.uuid.to_string(), uuid);
    }

    #[test]
    fn payload_kind_rejects_cross_family_identity_claims() {
        let key = SigningKey::generate();
        let compact = signed_jwt(
            &key,
            serde_json::json!({"alg": "ES384", "x5u": public_key_b64(&key)}),
            serde_json::json!({"xname": "token-player", "xid": "42", "cpk": public_key_b64(&key)}),
        );
        let legacy = signed_jwt(
            &key,
            serde_json::json!({"alg": "ES384", "x5u": public_key_b64(&key)}),
            serde_json::json!({"extraData": {"XUID": "42", "displayName": "chain-player", "identity": "00000000-0000-0000-0000-000000000042"}, "identityPublicKey": public_key_b64(&key)}),
        );
        assert!(parse_auth_payload(
            &AuthPayload::CertificateChain {
                chain: vec![compact.clone()],
                auth_type: bedrock_protocol_rs::packet::AuthType::SelfSigned
            },
            "client".to_owned(),
        )
        .is_err());
        assert!(parse_auth_payload(
            &AuthPayload::Token {
                token: legacy,
                auth_type: bedrock_protocol_rs::packet::AuthType::SelfSigned
            },
            "client".to_owned(),
        )
        .is_err());

        let parsed = parse_auth_payload(
            &AuthPayload::Token {
                token: compact,
                auth_type: bedrock_protocol_rs::packet::AuthType::SelfSigned,
            },
            "client".to_owned(),
        )
        .unwrap();
        assert_eq!(parsed.payload_kind, AuthPayloadKind::Token);
        assert_eq!(parsed.identity.display_name, "token-player");
        assert_eq!(parsed.identity.xuid, "42");
    }

    #[test]
    fn pinned_cloudburst_payload_kind_vectors_use_the_matching_identity_constructor() {
        // Pinned to Cloudburst Protocol 8c215aade: EncryptionUtils#validatePayload dispatches
        // CertificateChainPayload -> ChainValidationResult#createLegacyClaims and TokenPayload
        // -> validateToken -> ChainValidationResult#createClaims. These are fixed compact-JWS
        // vectors (signature is intentionally not consulted by the identity parser).
        const LEGACY_CERTIFICATE: &str = "eyJhbGciOiJFUzM4NCJ9.eyJpZGVudGl0eVB1YmxpY0tleSI6InBpbm5lZC1jbGllbnQta2V5IiwiZXh0cmFEYXRhIjp7IlhVSUQiOiIyNTM1NDI4NTgxODUwNzEyIiwiZGlzcGxheU5hbWUiOiJQaW5uZWRMZWdhY3kiLCJpZGVudGl0eSI6ImFkZmNmNWNhLTIwNmMtNDA0YS1hZWM0LWY1OWZmZjI2NGM5YiIsInRpdGxlSWQiOiI4OTY5Mjg3NyJ9fQ.c2ln";
        const COMPACT_TOKEN: &str = "eyJhbGciOiJFUzM4NCJ9.eyJ4bmFtZSI6IlBpbm5lZFRva2VuIiwieGlkIjoiMjUzNTQyODU4MTg1MDcxMiIsImNwayI6InBpbm5lZC1jbGllbnQta2V5IiwibWlkIjoicGlubmVkLXBsYXlmYWIiLCJleHAiOjQxMDI0NDQ4MDB9.c2ln";

        let legacy = parse_auth_payload(
            &AuthPayload::CertificateChain {
                chain: vec![LEGACY_CERTIFICATE.to_owned()],
                auth_type: bedrock_protocol_rs::packet::AuthType::SelfSigned,
            },
            "client".to_owned(),
        )
        .unwrap();
        assert_eq!(legacy.payload_kind, AuthPayloadKind::CertificateChain);
        assert_eq!(legacy.identity.display_name, "PinnedLegacy");
        assert_eq!(
            legacy.identity.uuid.to_string(),
            "adfcf5ca-206c-404a-aec4-f59fff264c9b"
        );

        let compact = parse_auth_payload(
            &AuthPayload::Token {
                token: COMPACT_TOKEN.to_owned(),
                auth_type: bedrock_protocol_rs::packet::AuthType::SelfSigned,
            },
            "client".to_owned(),
        )
        .unwrap();
        assert_eq!(compact.payload_kind, AuthPayloadKind::Token);
        assert_eq!(compact.identity.display_name, "PinnedToken");
        assert_eq!(compact.identity.xuid, "2535428581850712");
        assert_eq!(
            compact.identity.identity_public_key.as_deref(),
            Some("pinned-client-key")
        );
    }

    #[test]
    fn jwt_payload_uses_base64url_not_standard_base64() {
        // A byte sequence that encodes with '-' and '_' is valid base64url but invalid
        // standard base64. This proves the JWT boundary is URL-safe/no-padding.
        let payload_json = format!(r#"{{"xname":"{}","xid":"1","cpk":"-__-"}}"#, '\u{0fff}');
        let payload = URL_SAFE_NO_PAD.encode(payload_json.as_bytes());
        assert!(payload.contains('_'));
        let jwt = format!("eyJhbGciOiJFUzM4NCJ9.{payload}.signature");
        let parsed = decode_jwt_payload(&jwt).unwrap();
        assert_eq!(parsed.xname.as_deref(), Some("\u{0fff}"));
    }

    #[test]
    fn rejects_non_es384_jwt_even_if_the_signature_is_well_formed() {
        let key = SigningKey::generate();
        let jwt = signed_jwt(
            &key,
            serde_json::json!({"alg": "ES256"}),
            serde_json::json!({"DeviceOS": 1}),
        );
        assert!(verify_jwt_signature(&jwt, key.verifying_key()).is_err());
    }

    #[test]
    fn tampered_client_data_jwt_is_rejected_at_the_wire_boundary() {
        let key = SigningKey::generate();
        let jwt = signed_jwt(
            &key,
            serde_json::json!({"alg": "ES384"}),
            serde_json::json!({"DeviceOS": 1}),
        );
        let tampered = format!("{jwt}A");
        assert!(verify_client_data_jwt(&tampered, &public_key_b64(&key)).is_err());
    }

    #[test]
    fn complete_chain_and_tampered_chain_follow_cloudburst_rules() {
        let (chain, root) = chain_with(json!({"exp": NOW + 1}), json!({"exp": NOW + 1}), json!({"exp": NOW + 1}));
        verify_jwt_chain_with_root(&chain, &root, NOW).unwrap();
        let mut tampered = chain;
        tampered[2].push('A');
        assert!(verify_jwt_chain_with_root(&tampered, &root, NOW).is_err());
    }

    #[test]
    fn what_mojang_signed_only_holds_for_its_time() {
        let valid = json!({"exp": NOW + 1, "nbf": NOW});
        // The client signs the first one itself, so whatever it says about time is worth nothing
        for first in [json!({}), json!({"exp": 1}), json!({"nbf": NOW + 1_000_000})] {
            let (chain, root) = chain_with(first, valid.clone(), valid.clone());
            verify_jwt_chain_with_root(&chain, &root, NOW).unwrap();
        }
        for wrong in [json!({}), json!({"exp": NOW - 60}), json!({"exp": NOW + 1000, "nbf": NOW + 61})] {
            for (second, third) in [(&wrong, &valid), (&valid, &wrong)] {
                let (chain, root) = chain_with(json!({}), second.clone(), third.clone());
                assert!(verify_jwt_chain_with_root(&chain, &root, NOW).is_err(), "{second} {third}");
            }
        }
    }

    const NOW: u64 = 1_800_000_000;

    /// A chain with these claims next to the keys, and the key that stands for the one of Mojang.
    fn chain_with(
        first: serde_json::Value,
        second: serde_json::Value,
        third: serde_json::Value,
    ) -> (Vec<String>, VerifyingKey) {
        let keys: [_; 4] = std::array::from_fn(|_| SigningKey::generate());
        let entries = [first, second, third].into_iter().enumerate().map(|(index, mut claims)| {
            claims["identityPublicKey"] = public_key_b64(&keys[index + 1]).into();
            signed_jwt(&keys[index], json!({"alg": "ES384", "x5u": public_key_b64(&keys[index])}), claims)
        });
        (entries.collect(), *keys[1].verifying_key())
    }

    #[test]
    fn complete_three_hop_chain_uses_only_final_verified_identity_and_client_key() {
        // A full certificate chain can contain plausible but conflicting claims in each hop.
        // Cloudburst creates identity from the final verified certificate only; accepting an
        // earlier name/XUID/key would let an intermediary claim another player's identity.
        let first = SigningKey::generate();
        let mojang_root = SigningKey::generate();
        let third = SigningKey::generate();
        let client = SigningKey::generate();
        let client_key = public_key_b64(&client);
        let first_jwt = signed_jwt(
            &first,
            serde_json::json!({"alg": "ES384", "x5u": public_key_b64(&first)}),
            serde_json::json!({
                "identityPublicKey": public_key_b64(&mojang_root),
                "xname": "earlier-one", "xid": "100", "cpk": public_key_b64(&first)
            }),
        );
        let second_jwt = signed_jwt(
            &mojang_root,
            serde_json::json!({"alg": "ES384", "x5u": public_key_b64(&mojang_root)}),
            serde_json::json!({
                "identityPublicKey": public_key_b64(&third),
                "xname": "earlier-two", "xid": "200", "cpk": public_key_b64(&mojang_root), "exp": NOW + 1
            }),
        );
        let final_jwt = signed_jwt(
            &third,
            serde_json::json!({"alg": "ES384", "x5u": public_key_b64(&third)}),
            serde_json::json!({
                "identityPublicKey": public_key_b64(&client),
                "extraData": {
                    "XUID": "300", "displayName": "final-player",
                    "identity": "00000000-0000-0000-0000-000000000300"
                },
                "certificateAuthority": true, "exp": NOW + 1
            }),
        );
        let chain = vec![first_jwt, second_jwt, final_jwt];
        verify_jwt_chain_with_root(&chain, mojang_root.verifying_key(), NOW).unwrap();

        let client_data = signed_jwt(
            &client,
            serde_json::json!({"alg": "ES384"}),
            serde_json::json!({"DeviceOS": 7}),
        );
        let parsed = parse_auth_chain(chain, client_data.clone()).unwrap();
        assert_eq!(parsed.identity.display_name, "final-player");
        assert_eq!(parsed.identity.xuid, "300");
        assert_eq!(
            parsed.identity.identity_public_key.as_deref(),
            Some(client_key.as_str())
        );
        verify_client_data_jwt(
            &client_data,
            parsed.identity.identity_public_key.as_deref().unwrap(),
        )
        .unwrap();
    }

    #[test]
    fn malformed_spki_inputs_are_errors_not_panics() {
        // The RustCrypto DER parser is deliberately used as the single strict boundary.
        // Exercise malformed lengths, tags, truncation, and arbitrary deterministic bytes to
        // ensure malformed login certificates cannot turn an authentication failure into a
        // process panic.
        let cases = [
            Vec::new(),
            vec![0x30],
            vec![0x30, 0x82, 0xff, 0xff],
            vec![0xff; 16],
            (0u8..=255).collect::<Vec<_>>(),
        ];
        for der in cases {
            let encoded = STANDARD_NO_PAD.encode(der);
            assert!(
                std::panic::catch_unwind(|| parse_ec_public_key(&encoded)).is_ok(),
                "malformed SPKI must not panic"
            );
            assert!(parse_ec_public_key(&encoded).is_err());
        }

        // A short deterministic corpus catches parser edge cases without relying on an
        // external fuzz target in the normal unit-test path.
        for length in 0..128usize {
            let bytes: Vec<u8> = (0..length)
                .map(|index| (index as u8).wrapping_mul(37).wrapping_add(length as u8))
                .collect();
            let encoded = STANDARD_NO_PAD.encode(bytes);
            assert!(std::panic::catch_unwind(|| parse_ec_public_key(&encoded)).is_ok());
        }
    }

    /// What a public key starts with in its X.509 form, the point follows
    const KEY_START: &[u8] = b"\x30\x76\x30\x10\x06\x07\x2a\x86\x48\xce\x3d\x02\x01\x06\x05\x2b\x81\x04\x00\x22\x03\x62\x00";

    /// The client is ring here, so that an error of our library can't cancel itself out
    #[test]
    fn a_client_with_another_library_gets_the_same_key() {
        use ring::agreement::{agree_ephemeral, EphemeralPrivateKey, UnparsedPublicKey, ECDH_P384};
        use ring::signature::{self, ECDSA_P384_SHA384_FIXED};

        let client = EphemeralPrivateKey::generate(&ECDH_P384, &ring::rand::SystemRandom::new()).unwrap();
        let point = client.compute_public_key().unwrap();
        let handshake =
            create_encryption_handshake(&STANDARD.encode([KEY_START, point.as_ref()].concat())).unwrap();

        let header = decode_jwt_header(&handshake.jwt).unwrap();
        let server = STANDARD.decode(header.x5u.unwrap()).unwrap();
        let server = server.strip_prefix(KEY_START).unwrap();
        let (signed, signature) = handshake.jwt.rsplit_once('.').unwrap();
        signature::UnparsedPublicKey::new(&ECDSA_P384_SHA384_FIXED, server)
            .verify(signed.as_bytes(), &URL_SAFE_NO_PAD.decode(signature).unwrap())
            .unwrap();

        let body = URL_SAFE_NO_PAD.decode(signed.split_once('.').unwrap().1).unwrap();
        let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
        let salt = STANDARD.decode(body["salt"].as_str().unwrap()).unwrap();
        assert_eq!(salt.len(), 16);
        let shared = UnparsedPublicKey::new(&ECDH_P384, server);
        let key = agree_ephemeral(client, &shared, |secret| {
            ring::digest::digest(&ring::digest::SHA256, &[&salt, secret].concat())
        });
        assert_eq!(key.unwrap().as_ref(), handshake.encryption_key);
    }

    #[test]
    fn a_login_signed_by_another_library_counts() {
        use ring::signature::{EcdsaKeyPair, KeyPair, ECDSA_P384_SHA384_FIXED_SIGNING};

        let random = ring::rand::SystemRandom::new();
        let new_key = || {
            let key = EcdsaKeyPair::generate_pkcs8(&ECDSA_P384_SHA384_FIXED_SIGNING, &random).unwrap();
            EcdsaKeyPair::from_pkcs8(&ECDSA_P384_SHA384_FIXED_SIGNING, key.as_ref(), &random).unwrap()
        };
        let (client, stranger) = (new_key(), new_key());
        let public = parse_public_key(
            &STANDARD.encode([KEY_START, client.public_key().as_ref()].concat()),
        )
        .unwrap();
        for (key, counts) in [(client, true), (stranger, false)] {
            let signed = format!("{}.e30", URL_SAFE_NO_PAD.encode(r#"{"alg":"ES384"}"#));
            let signature = URL_SAFE_NO_PAD.encode(key.sign(&random, signed.as_bytes()).unwrap());
            assert_eq!(verify_jwt_signature(&format!("{signed}.{signature}"), &public).unwrap(), counts);
        }
    }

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
        assert!(
            result.is_ok(),
            "Failed to parse Mojang's public key: {:?}",
            result.err()
        );
    }
}
