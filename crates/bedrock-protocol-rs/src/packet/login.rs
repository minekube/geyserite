//! Login packet
//!
//! Sent by the client to authenticate with the server.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/LoginPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/LoginPacket.java
//!
//! Serializers: v291, v818
//!
//! Packet ID: 1
//!
//! ## Authentication Payload Types
//!
//! - **v291 (< v818):** authChainData is a JSON object `{"chain": ["jwt1", "jwt2"]}`
//! - **v818+:** authChainData is a JSON object with:
//!   - `AuthenticationType`: integer (0=FULL, 1=GUEST, 2=SELF_SIGNED)
//!   - `Certificate`: For CertificateChainPayload, JSON `{"chain": [...]}`
//!   - `Token`: For TokenPayload, the token string
//!
//! This implementation uses [AuthPayload] to represent both formats.

use bytes::{Buf, BufMut, Bytes, BytesMut};

use super::VersionedPacket;
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};
use crate::wire::Codec;

/// Authentication type for the player.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/auth/AuthType.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AuthType {
    /// Player auth status is unknown. Default value for legacy clients (< v818).
    #[default]
    Unknown,
    /// Player is authenticated directly to Mojang auth servers.
    Full,
    /// Split screen player using the host's authentication token.
    Guest,
    /// This player is not authenticated with Mojang auth servers.
    SelfSigned,
}

impl AuthType {
    /// Convert from wire format ordinal (v818+).
    /// Wire format is: 0=FULL, 1=GUEST, 2=SELF_SIGNED
    /// Enum ordinal is offset by 1 (UNKNOWN=0, FULL=1, GUEST=2, SELF_SIGNED=3)
    pub fn from_wire_ordinal(ordinal: i32) -> Option<Self> {
        match ordinal {
            0 => Some(AuthType::Full),
            1 => Some(AuthType::Guest),
            2 => Some(AuthType::SelfSigned),
            _ => None,
        }
    }

    /// Convert to wire format ordinal (v818+).
    /// Returns None for Unknown (not supported in v818+).
    pub fn to_wire_ordinal(self) -> Option<i32> {
        match self {
            AuthType::Unknown => None,
            AuthType::Full => Some(0),
            AuthType::Guest => Some(1),
            AuthType::SelfSigned => Some(2),
        }
    }
}

/// Authentication payload.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/auth/AuthPayload.java
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthPayload {
    /// Certificate chain payload (standard authentication).
    /// Contains a list of JWT strings forming the certificate chain.
    ///
    /// Ported from: org/cloudburstmc/protocol/bedrock/data/auth/CertificateChainPayload.java
    CertificateChain {
        chain: Vec<String>,
        auth_type: AuthType,
    },
    /// Token payload (split screen / guest authentication).
    /// Contains a single token string.
    ///
    /// Ported from: org/cloudburstmc/protocol/bedrock/data/auth/TokenPayload.java
    Token { token: String, auth_type: AuthType },
}

impl Default for AuthPayload {
    fn default() -> Self {
        AuthPayload::CertificateChain {
            chain: Vec::new(),
            auth_type: AuthType::Unknown,
        }
    }
}

impl AuthPayload {
    /// Get the authentication type.
    pub fn auth_type(&self) -> AuthType {
        match self {
            AuthPayload::CertificateChain { auth_type, .. } => *auth_type,
            AuthPayload::Token { auth_type, .. } => *auth_type,
        }
    }

    /// Create a CertificateChain payload with Unknown auth type (for legacy v291).
    pub fn certificate_chain_legacy(chain: Vec<String>) -> Self {
        AuthPayload::CertificateChain {
            chain,
            auth_type: AuthType::Unknown,
        }
    }

    /// Create a CertificateChain payload with specified auth type (for v818+).
    pub fn certificate_chain(chain: Vec<String>, auth_type: AuthType) -> Self {
        AuthPayload::CertificateChain { chain, auth_type }
    }

    /// Create a Token payload (v818+ only, must have non-Unknown auth type).
    pub fn token(token: String, auth_type: AuthType) -> Self {
        AuthPayload::Token { token, auth_type }
    }
}

/// Packet ID: 1
///
/// Sent by the client to authenticate with the server.
///
/// ## Version History
/// - v291: Initial version - authChainData is `{"chain": [...]}`
/// - v818: New format with AuthenticationType, Certificate, and Token fields
///
/// ## Wire Format (both versions)
/// - protocolVersion: big-endian i32
/// - payload length: unsigned VarInt
/// - authChainData length: little-endian i32
/// - authChainData: UTF-8 string (JSON, format varies by version)
/// - clientDataJwt length: little-endian i32
/// - clientDataJwt: UTF-8 string (single JWT)
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/LoginPacket.java
#[derive(Debug, Clone, Default)]
pub struct LoginPacket {
    /// Protocol version the client is using.
    pub protocol_version: i32,
    /// Authentication payload containing certificate chain or token.
    pub auth_payload: AuthPayload,
    /// Client data JWT signed by the client (contains skin, device info, etc.)
    pub client_data_jwt: String,
}

/// Protocol version where the new v818 auth format was introduced.
const V818_PROTOCOL_VERSION: i32 = 818;

impl LoginPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 1;

    /// Create a new LoginPacket with a CertificateChain payload (most common).
    pub fn new(protocol_version: i32, chain: Vec<String>, client_data_jwt: String) -> Self {
        Self {
            protocol_version,
            auth_payload: AuthPayload::certificate_chain_legacy(chain),
            client_data_jwt,
        }
    }

    /// Create a new LoginPacket with a specific auth payload.
    pub fn with_auth_payload(
        protocol_version: i32,
        auth_payload: AuthPayload,
        client_data_jwt: String,
    ) -> Self {
        Self {
            protocol_version,
            auth_payload,
            client_data_jwt,
        }
    }
}

impl VersionedPacket for LoginPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        // Protocol version (big-endian i32)
        buf.put_i32(self.protocol_version);

        write_jwts(&self.auth_payload, &self.client_data_jwt, buf, version)
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        // Protocol version (big-endian i32)
        if buf.remaining() < 4 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let protocol_version = buf.get_i32();

        let (auth_payload, client_data_jwt) = read_jwts(buf, version)?;

        Ok(Self {
            protocol_version,
            auth_payload,
            client_data_jwt,
        })
    }
}

fn write_jwts(auth_payload: &AuthPayload, client_data_jwt: &str, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
    let auth_json = if version >= V818_PROTOCOL_VERSION {
        write_auth_jwt_v818(auth_payload)?
    } else {
        write_auth_jwt_v291(auth_payload)?
    };
    buf.write_unsigned_var_int((4 + auth_json.len() + 4 + client_data_jwt.len()) as u32);
    for jwt in [&auth_json, client_data_jwt] {
        buf.put_i32_le(jwt.len() as i32);
        buf.extend_from_slice(jwt.as_bytes());
    }
    Ok(())
}

fn read_jwts(buf: &mut Bytes, version: i32) -> Result<(AuthPayload, String), ProtocolError> {
    let payload_length = buf.read_unsigned_var_int()? as usize;
    if buf.remaining() < payload_length {
        return Err(ProtocolError::BufferUnderflow);
    }
    let mut jwts = buf.split_to(payload_length);
    let auth_json = read_bounded(&mut jwts, MAX_AUTH_PAYLOAD_LENGTH, "Auth payload")?;
    let auth_payload = if version >= V818_PROTOCOL_VERSION {
        read_auth_jwt_v818(&auth_json)?
    } else {
        read_auth_jwt_v291(&auth_json)?
    };
    Ok((auth_payload, read_bounded(&mut jwts, MAX_CLIENT_JWT_LENGTH, "Client data")?))
}

/// The rest of a login after the version, which is all that a [`SubClientLoginPacket`](super::SubClientLoginPacket) has
pub(super) struct Jwts;
impl Codec<(AuthPayload, String)> for Jwts {
    fn write((auth_payload, client_data_jwt): &(AuthPayload, String), buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        write_jwts(auth_payload, client_data_jwt, buf, version)
    }
    fn read(buf: &mut Bytes, version: i32) -> Result<(AuthPayload, String), ProtocolError> {
        read_jwts(buf, version)
    }
}

// Ported from: org/cloudburstmc/protocol/bedrock/codec/LoginLimits.java

/// Longest auth payload (the chain or token JSON) in bytes. Real ones are a few KB.
const MAX_AUTH_PAYLOAD_LENGTH: usize = 128 * 1024;
/// Longest client data JWT in bytes. Persona skins make real ones several hundred KB.
const MAX_CLIENT_JWT_LENGTH: usize = 10 * 1024 * 1024;
/// Deepest nesting of objects and arrays in the auth payload. Real ones nest two levels.
const MAX_JSON_DEPTH: usize = 8;

fn read_bounded(buf: &mut Bytes, max: usize, what: &str) -> Result<String, ProtocolError> {
    if buf.remaining() < 4 {
        return Err(ProtocolError::BufferUnderflow);
    }
    let length = buf.get_u32_le() as usize;
    if length > max {
        return Err(ProtocolError::DeserializeError(format!("{what} length {length} is out of bounds")));
    }
    if buf.remaining() < length {
        return Err(ProtocolError::BufferUnderflow);
    }
    // Java replaces what is not UTF-8
    Ok(String::from_utf8_lossy(&buf.split_to(length)).into_owned())
}

fn parse_json(json: &str) -> Result<serde_json::Value, ProtocolError> {
    let mut depth = 0usize;
    let mut in_string = false;
    let mut bytes = json.bytes();
    while let Some(byte) = bytes.next() {
        match byte {
            b'\\' if in_string => {
                bytes.next();
            }
            b'"' => in_string = !in_string,
            b'[' | b'{' if !in_string => {
                depth += 1;
                if depth > MAX_JSON_DEPTH {
                    return Err(ProtocolError::DeserializeError(format!(
                        "Login JSON nests deeper than {MAX_JSON_DEPTH} levels"
                    )));
                }
            }
            b']' | b'}' if !in_string => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    serde_json::from_str(json)
        .map_err(|e| ProtocolError::DeserializeError(format!("Failed to parse auth JSON: {e}")))
}

// ============================================================================
// v291 format serialization
// ============================================================================

/// Write auth JWT in v291 format: `{"chain": ["jwt1", "jwt2"]}`
fn write_auth_jwt_v291(payload: &AuthPayload) -> Result<String, ProtocolError> {
    match payload {
        AuthPayload::CertificateChain { chain, .. } => {
            let json = serde_json::json!({ "chain": chain });
            serde_json::to_string(&json).map_err(|e| {
                ProtocolError::SerializeError(format!("Failed to serialize auth chain: {e}"))
            })
        }
        AuthPayload::Token { .. } => Err(ProtocolError::SerializeError(
            "TokenPayload is not supported in v291 format".to_string(),
        )),
    }
}

/// Read auth JWT in v291 format: `{"chain": ["jwt1", "jwt2"]}`
fn read_auth_jwt_v291(auth_json: &str) -> Result<AuthPayload, ProtocolError> {
    let json = parse_json(auth_json)?;

    let chain = json
        .get("chain")
        .and_then(|v| v.as_array())
        .ok_or_else(|| {
            ProtocolError::DeserializeError("Invalid login chain: missing 'chain' array".to_string())
        })?;

    let chain: Vec<String> = chain
        .iter()
        .map(|v| {
            v.as_str()
                .map(ToString::to_string)
                .ok_or_else(|| {
                    ProtocolError::DeserializeError("Expected String in login chain".to_string())
                })
        })
        .collect::<Result<_, _>>()?;

    Ok(AuthPayload::certificate_chain_legacy(chain))
}

// ============================================================================
// v818 format serialization
// ============================================================================

/// Write auth JWT in v818 format:
/// ```json
/// {
///   "AuthenticationType": 0,  // 0=FULL, 1=GUEST, 2=SELF_SIGNED
///   "Certificate": "{\"chain\": [...]}",  // OR
///   "Token": "..."
/// }
/// ```
fn write_auth_jwt_v818(payload: &AuthPayload) -> Result<String, ProtocolError> {
    let auth_type = payload.auth_type();
    if auth_type == AuthType::Unknown {
        return Err(ProtocolError::SerializeError(
            "v818 requires non-UNKNOWN AuthType for login".to_string(),
        ));
    }

    let auth_type_ordinal = auth_type.to_wire_ordinal().ok_or_else(|| {
        ProtocolError::SerializeError("Invalid auth type for v818 format".to_string())
    })?;

    let json = match payload {
        AuthPayload::CertificateChain { chain, .. } => {
            let cert_json = serde_json::json!({ "chain": chain });
            let cert_str = serde_json::to_string(&cert_json).map_err(|e| {
                ProtocolError::SerializeError(format!("Failed to serialize certificate chain: {e}"))
            })?;
            serde_json::json!({
                "AuthenticationType": auth_type_ordinal,
                "Certificate": cert_str,
                "Token": ""
            })
        }
        AuthPayload::Token { token, .. } => {
            serde_json::json!({
                "AuthenticationType": auth_type_ordinal,
                "Token": token,
                "Certificate": ""
            })
        }
    };

    serde_json::to_string(&json).map_err(|e| {
        ProtocolError::SerializeError(format!("Failed to serialize auth payload: {e}"))
    })
}

/// Read auth JWT in v818 format.
fn read_auth_jwt_v818(auth_json: &str) -> Result<AuthPayload, ProtocolError> {
    let json = parse_json(auth_json)?;

    // Current clients use AuthenticationType. gophertunnel's explicit
    // offline/legacy mode is a narrow compatibility exception: it negotiates
    // the current network protocol but emits the old self-signed
    // `{"chain":[...]}` certificate envelope. Preserve only that envelope as
    // SELF_SIGNED, so the normal handler still applies its
    // `validate-bedrock-login: false` gate. A Token without AuthenticationType
    // remains invalid.
    if json.get("AuthenticationType").is_none() {
        return legacy_v818_self_signed(read_auth_jwt_v291(auth_json)?);
    }
    let auth_type_ordinal = json
        .get("AuthenticationType")
        .and_then(serde_json::Value::as_i64)
        .ok_or_else(|| {
            ProtocolError::DeserializeError("Missing AuthenticationType in JWT".to_string())
        })? as i32;

    let auth_type = AuthType::from_wire_ordinal(auth_type_ordinal).ok_or_else(|| {
        ProtocolError::DeserializeError(format!(
            "Invalid AuthenticationType ordinal: {auth_type_ordinal}"
        ))
    })?;

    // Token takes precedence over Certificate.
    //
    // LoginSerializer_v818.readAuthJwt checks Token first and only falls back to
    // Certificate when Token is absent or empty. The writer always emits both
    // keys, setting the unused one to "", so precedence - not presence - decides
    // which payload a login carries. Checking Certificate first misreads any
    // login that carries a Token next to an unused certificate.
    if let Some(token) = json.get("Token").and_then(|v| v.as_str()) {
        if !token.is_empty() {
            return Ok(AuthPayload::token(token.to_string(), auth_type));
        }
    }

    if let Some(cert_str) = json.get("Certificate").and_then(|v| v.as_str()) {
        if !cert_str.is_empty() {
            let cert_json = parse_json(cert_str)?;

            let chain = cert_json
                .get("chain")
                .and_then(|v| v.as_array())
                .ok_or_else(|| {
                    ProtocolError::DeserializeError("Invalid Certificate chain in JWT".to_string())
                })?;

            let chain: Result<Vec<String>, ProtocolError> = chain.iter().map(|value| {
                value.as_str().map(str::to_owned).ok_or_else(|| ProtocolError::DeserializeError("Certificate chain contains a non-string entry".to_owned()))
            }).collect();

            return Ok(AuthPayload::certificate_chain(chain?, auth_type));
        }
    }

    Err(ProtocolError::DeserializeError(
        "Invalid AuthPayload in JWT: neither Token nor Certificate provided".to_string(),
    ))
}

fn legacy_v818_self_signed(legacy: AuthPayload) -> Result<AuthPayload, ProtocolError> {
    match legacy {
        AuthPayload::CertificateChain { chain, .. } => {
            Ok(AuthPayload::certificate_chain(chain, AuthType::SelfSigned))
        }
        AuthPayload::Token { .. } => Err(ProtocolError::DeserializeError(
            "Legacy v818 login fallback requires a certificate chain".to_string(),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip_v291() {
        let chain = vec!["eyJ0eXAiOiJKV1QiLCJhbGciOiJFUzM4NCJ9".to_string()];
        let packet = LoginPacket::new(
            649,
            chain.clone(),
            "eyJ0eXAiOiJKV1QiLCJhbGciOiJFUzM4NCJ9".to_string(),
        );

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = LoginPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.protocol_version, 649);
        match &decoded.auth_payload {
            AuthPayload::CertificateChain {
                chain: decoded_chain,
                auth_type,
            } => {
                assert_eq!(decoded_chain, &chain);
                assert_eq!(*auth_type, AuthType::Unknown);
            }
            AuthPayload::Token { .. } => panic!("Expected CertificateChain payload"),
        }
        assert!(decoded.client_data_jwt.starts_with("eyJ"));
    }

    #[test]
    fn test_roundtrip_v818_certificate() {
        let chain = vec![
            "eyJhbGciOiJFUzM4NCIsIng1dSI6Ik1IWXdFQVlIS29aSXpqMENBUVlGSzRFRUFDSURZZ0FFIn0".to_string(),
        ];
        let packet = LoginPacket::with_auth_payload(
            818,
            AuthPayload::certificate_chain(chain.clone(), AuthType::Full),
            "client_jwt_data".to_string(),
        );

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 818).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = LoginPacket::deserialize(&mut read_buf, 818).unwrap();

        assert_eq!(decoded.protocol_version, 818);
        match &decoded.auth_payload {
            AuthPayload::CertificateChain {
                chain: decoded_chain,
                auth_type,
            } => {
                assert_eq!(decoded_chain, &chain);
                assert_eq!(*auth_type, AuthType::Full);
            }
            AuthPayload::Token { .. } => panic!("Expected CertificateChain payload"),
        }
        assert_eq!(decoded.client_data_jwt, "client_jwt_data");
    }

    #[test]
    fn test_roundtrip_v818_token() {
        let packet = LoginPacket::with_auth_payload(
            818,
            AuthPayload::token("my_auth_token".to_string(), AuthType::Guest),
            "client_jwt_data".to_string(),
        );

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 818).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = LoginPacket::deserialize(&mut read_buf, 818).unwrap();

        assert_eq!(decoded.protocol_version, 818);
        match &decoded.auth_payload {
            AuthPayload::Token { token, auth_type } => {
                assert_eq!(token, "my_auth_token");
                assert_eq!(*auth_type, AuthType::Guest);
            }
            AuthPayload::CertificateChain { .. } => panic!("Expected Token payload"),
        }
    }

    #[test]
    fn cloudburst_v818_token_precedence_and_malformed_chain_vectors() {
        let token_first = r#"{"AuthenticationType":2,"Token":"self-signed-token","Certificate":"{\"chain\":[\"certificate\"]}"}"#;
        assert!(matches!(read_auth_jwt_v818(token_first).unwrap(), AuthPayload::Token { token, auth_type: AuthType::SelfSigned } if token == "self-signed-token"));
        let non_string_chain = r#"{"AuthenticationType":0,"Token":"","Certificate":"{\"chain\":[\"certificate\",7]}"}"#;
        assert!(read_auth_jwt_v818(non_string_chain).is_err());
        let certificate_fallback = r#"{"AuthenticationType":0,"Token":"","Certificate":"{\"chain\":[\"certificate\"]}"}"#;
        assert!(matches!(read_auth_jwt_v818(certificate_fallback).unwrap(), AuthPayload::CertificateChain { chain, auth_type: AuthType::Full } if chain == vec!["certificate"]));
    }

    #[test]
    fn v818_accepts_only_legacy_certificate_envelope_as_self_signed() {
        let legacy = r#"{"chain":["self-signed-certificate"]}"#;
        assert!(matches!(
            read_auth_jwt_v818(legacy).unwrap(),
            AuthPayload::CertificateChain { chain, auth_type: AuthType::SelfSigned }
                if chain == vec!["self-signed-certificate"]
        ));
        assert!(read_auth_jwt_v818(r#"{"Token":"not-allowed-without-auth-type"}"#).is_err());
    }

    #[test]
    fn v818_legacy_fallback_rejects_a_token_without_panicking() {
        let err = legacy_v818_self_signed(AuthPayload::token(
            "not-a-certificate-chain".to_string(),
            AuthType::SelfSigned,
        ))
        .unwrap_err();
        assert!(matches!(
            err,
            ProtocolError::DeserializeError(message)
                if message == "Legacy v818 login fallback requires a certificate chain"
        ));
    }

    #[test]
    fn too_long_and_too_deep_logins_are_refused() {
        let decode = |version, auth_length: usize, auth: &str, client_length: usize| {
            let mut jwts = BytesMut::new();
            jwts.put_i32_le(auth_length as i32);
            jwts.put_slice(auth.as_bytes());
            jwts.put_i32_le(client_length as i32);
            let mut buf = BytesMut::new();
            buf.put_i32(version);
            buf.write_unsigned_var_int(jwts.len() as u32);
            buf.extend_from_slice(&jwts);
            LoginPacket::deserialize(&mut buf.freeze(), version)
        };
        let refused = |version, auth: &str, client_length, message| {
            let error = decode(version, auth.len(), auth, client_length).unwrap_err().to_string();
            assert!(error.contains(message), "{error}");
        };
        let nested = |depth| format!("{}{}", "[".repeat(depth), "]".repeat(depth));
        let chain = |depth| format!(r#"{{"a":"[[[[[[[[[[\"[[[[","b":{},"chain":["x.y.z"]}}"#, nested(depth));

        decode(291, chain(7).len(), &chain(7), 0).unwrap();
        refused(291, &chain(8), 0, "nests deeper");
        refused(291, &chain(1), MAX_CLIENT_JWT_LENGTH + 1, "out of bounds");
        let error = decode(818, MAX_AUTH_PAYLOAD_LENGTH + 1, "", 0).unwrap_err().to_string();
        assert!(error.contains("out of bounds"), "{error}");
        // The certificate is JSON in a string of the JSON
        let outer = |chain| serde_json::json!({"AuthenticationType": 0, "Certificate": chain, "Token": ""}).to_string();
        decode(818, outer(chain(7)).len(), &outer(chain(7)), 0).unwrap();
        refused(818, &outer(chain(8)), 0, "nests deeper");
    }

    #[test]
    fn test_empty_chain_v291() {
        let packet = LoginPacket::new(291, Vec::new(), String::new());

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = LoginPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.protocol_version, 291);
        match &decoded.auth_payload {
            AuthPayload::CertificateChain { chain, .. } => {
                assert!(chain.is_empty());
            }
            AuthPayload::Token { .. } => panic!("Expected CertificateChain payload"),
        }
        assert!(decoded.client_data_jwt.is_empty());
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(LoginPacket::PACKET_ID, 1);
        assert_eq!(LoginPacket::packet_id(), 1);
    }

    #[test]
    fn test_auth_type_ordinals() {
        // Wire format: 0=FULL, 1=GUEST, 2=SELF_SIGNED
        assert_eq!(AuthType::from_wire_ordinal(0), Some(AuthType::Full));
        assert_eq!(AuthType::from_wire_ordinal(1), Some(AuthType::Guest));
        assert_eq!(AuthType::from_wire_ordinal(2), Some(AuthType::SelfSigned));
        assert_eq!(AuthType::from_wire_ordinal(3), None);
        assert_eq!(AuthType::from_wire_ordinal(-1), None);

        assert_eq!(AuthType::Full.to_wire_ordinal(), Some(0));
        assert_eq!(AuthType::Guest.to_wire_ordinal(), Some(1));
        assert_eq!(AuthType::SelfSigned.to_wire_ordinal(), Some(2));
        assert_eq!(AuthType::Unknown.to_wire_ordinal(), None);
    }

    #[test]
    fn test_v818_requires_non_unknown_auth_type() {
        let packet = LoginPacket::with_auth_payload(
            818,
            AuthPayload::certificate_chain_legacy(vec!["jwt".to_string()]),
            "client".to_string(),
        );

        let mut buf = BytesMut::new();
        // Serializing v818 with Unknown auth type should fail
        let result = packet.serialize(&mut buf, 818);
        assert!(result.is_err());
    }

    #[test]
    fn test_v291_does_not_support_token_payload() {
        let packet = LoginPacket::with_auth_payload(
            291,
            AuthPayload::token("token".to_string(), AuthType::Guest),
            "client".to_string(),
        );

        let mut buf = BytesMut::new();
        // Serializing v291 with Token payload should fail
        let result = packet.serialize(&mut buf, 291);
        assert!(result.is_err());
    }
}
