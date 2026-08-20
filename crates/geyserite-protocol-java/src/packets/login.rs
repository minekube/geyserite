//! Login state packets
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/packet/login/
//! Link: https://github.com/GeyserMC/MCProtocolLib/tree/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/packet/login
//!
//! These packets are used during the login phase of the Minecraft protocol.

use bytes::{Buf, BufMut, Bytes, BytesMut};
use uuid::Uuid;

use crate::error::Result;
use crate::packet::{read_string, read_varint, write_string, write_varint};
use crate::registry::MinecraftPacket;

// ============================================================================
// Serverbound Login Packets
// ============================================================================

/// Login start packet - initiates login
///
/// Ported from: ServerboundHelloPacket.java
/// Sent by the client to start the login process.
#[derive(Debug, Clone)]
pub struct ServerboundLoginHelloPacket {
    /// Player username
    pub username: String,
    /// Player profile UUID
    pub profile_id: Uuid,
}

impl ServerboundLoginHelloPacket {
    pub fn new(username: String, profile_id: Uuid) -> Self {
        Self { username, profile_id }
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        write_string(buf, &self.username);
        buf.put_u64(self.profile_id.as_u128().wrapping_shr(64) as u64);
        buf.put_u64(self.profile_id.as_u128() as u64);
    }
}

impl MinecraftPacket for ServerboundLoginHelloPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let username = read_string(buf)?;
        let hi = buf.get_u64();
        let lo = buf.get_u64();
        let profile_id = Uuid::from_u128(((hi as u128) << 64) | (lo as u128));
        Ok(Self { username, profile_id })
    }
}

/// Encryption response packet
///
/// Ported from: ServerboundKeyPacket.java
/// Sent by the client in response to encryption request.
#[derive(Debug, Clone)]
pub struct ServerboundKeyPacket {
    /// Encrypted shared secret
    pub shared_secret: Vec<u8>,
    /// Encrypted verify token
    pub encrypted_challenge: Vec<u8>,
}

impl ServerboundKeyPacket {
    pub fn new(shared_secret: Vec<u8>, encrypted_challenge: Vec<u8>) -> Self {
        Self { shared_secret, encrypted_challenge }
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        write_varint(buf, self.shared_secret.len() as i32);
        buf.put_slice(&self.shared_secret);
        write_varint(buf, self.encrypted_challenge.len() as i32);
        buf.put_slice(&self.encrypted_challenge);
    }
}

impl MinecraftPacket for ServerboundKeyPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let secret_len = read_varint(buf)? as usize;
        let mut shared_secret = vec![0u8; secret_len];
        buf.copy_to_slice(&mut shared_secret);
        let challenge_len = read_varint(buf)? as usize;
        let mut encrypted_challenge = vec![0u8; challenge_len];
        buf.copy_to_slice(&mut encrypted_challenge);
        Ok(Self { shared_secret, encrypted_challenge })
    }
}

// Note: ServerboundCustomQueryAnswerPacket is defined in serverbound.rs

/// Login acknowledged packet
///
/// Ported from: ServerboundLoginAcknowledgedPacket.java
/// Sent by client to acknowledge login success and transition to config phase.
#[derive(Debug, Clone, Copy, Default)]
pub struct ServerboundLoginAcknowledgedPacket;

impl ServerboundLoginAcknowledgedPacket {
    pub fn new() -> Self {
        Self
    }

    pub fn encode(&self, _: &mut BytesMut) {
        // No payload - marker packet per protocol spec
    }
}

impl MinecraftPacket for ServerboundLoginAcknowledgedPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }

    fn deserialize(_: &mut Bytes) -> Result<Self> {
        // No payload - marker packet per protocol spec
        Ok(Self)
    }
}

// ============================================================================
// Clientbound Login Packets
// ============================================================================

/// Login disconnect packet
///
/// Ported from: ClientboundLoginDisconnectPacket.java
/// Sent by the server to disconnect during login.
#[derive(Debug, Clone)]
pub struct ClientboundLoginDisconnectPacket {
    /// Disconnect reason (JSON text component)
    pub reason: String,
}

impl ClientboundLoginDisconnectPacket {
    pub fn new(reason: String) -> Self {
        Self { reason }
    }
}

impl MinecraftPacket for ClientboundLoginDisconnectPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_string(buf, &self.reason);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        Ok(Self {
            reason: read_string(buf)?,
        })
    }
}

/// Encryption request packet
///
/// Ported from: ClientboundHelloPacket.java
/// Sent by the server to request encryption.
#[derive(Debug, Clone)]
pub struct ClientboundLoginHelloPacket {
    /// Server ID (empty string for online mode)
    pub server_id: String,
    /// Server's RSA public key (DER encoded)
    pub public_key: Vec<u8>,
    /// Verify token/challenge
    pub challenge: Vec<u8>,
    /// Whether authentication should happen
    pub should_authenticate: bool,
}

impl ClientboundLoginHelloPacket {
    pub fn new(server_id: String, public_key: Vec<u8>, challenge: Vec<u8>, should_authenticate: bool) -> Self {
        Self { server_id, public_key, challenge, should_authenticate }
    }
}

impl MinecraftPacket for ClientboundLoginHelloPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_string(buf, &self.server_id);
        write_varint(buf, self.public_key.len() as i32);
        buf.put_slice(&self.public_key);
        write_varint(buf, self.challenge.len() as i32);
        buf.put_slice(&self.challenge);
        buf.put_u8(if self.should_authenticate { 1 } else { 0 });
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let server_id = read_string(buf)?;
        let key_len = read_varint(buf)? as usize;
        let mut public_key = vec![0u8; key_len];
        buf.copy_to_slice(&mut public_key);
        let challenge_len = read_varint(buf)? as usize;
        let mut challenge = vec![0u8; challenge_len];
        buf.copy_to_slice(&mut challenge);
        let should_authenticate = buf.get_u8() != 0;
        Ok(Self { server_id, public_key, challenge, should_authenticate })
    }
}

/// Login success packet
///
/// Ported from: ClientboundLoginFinishedPacket.java
/// Sent by the server to indicate successful login.
///
/// New in protocol 776 (26.2): a `sessionId` UUID is appended after the game profile
/// (`MinecraftTypes.readStaticGameProfile`/`writeStaticGameProfile`).
#[derive(Debug, Clone)]
pub struct ClientboundLoginFinishedPacket {
    /// Player UUID
    pub profile_id: Uuid,
    /// Player username
    pub username: String,
    /// Profile properties (skin, cape, etc.)
    pub properties: Vec<ProfileProperty>,
    /// Session UUID. New in protocol 776 (26.2).
    pub session_id: Uuid,
}

/// Profile property for login
#[derive(Debug, Clone)]
pub struct ProfileProperty {
    pub name: String,
    pub value: String,
    pub signature: Option<String>,
}

impl ClientboundLoginFinishedPacket {
    pub fn new(
        profile_id: Uuid,
        username: String,
        properties: Vec<ProfileProperty>,
        session_id: Uuid,
    ) -> Self {
        Self {
            profile_id,
            username,
            properties,
            session_id,
        }
    }
}

impl MinecraftPacket for ClientboundLoginFinishedPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        buf.put_u64(self.profile_id.as_u128().wrapping_shr(64) as u64);
        buf.put_u64(self.profile_id.as_u128() as u64);
        write_string(buf, &self.username);
        write_varint(buf, self.properties.len() as i32);
        for prop in &self.properties {
            write_string(buf, &prop.name);
            write_string(buf, &prop.value);
            if let Some(ref sig) = prop.signature {
                buf.put_u8(1);
                write_string(buf, sig);
            } else {
                buf.put_u8(0);
            }
        }
        buf.put_u64(self.session_id.as_u128().wrapping_shr(64) as u64);
        buf.put_u64(self.session_id.as_u128() as u64);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let hi = buf.get_u64();
        let lo = buf.get_u64();
        let profile_id = Uuid::from_u128(((hi as u128) << 64) | (lo as u128));
        let username = read_string(buf)?;
        let prop_count = read_varint(buf)? as usize;
        let mut properties = Vec::with_capacity(prop_count);
        for _ in 0..prop_count {
            let name = read_string(buf)?;
            let value = read_string(buf)?;
            let has_sig = buf.get_u8() != 0;
            let signature = if has_sig {
                Some(read_string(buf)?)
            } else {
                None
            };
            properties.push(ProfileProperty { name, value, signature });
        }

        if buf.remaining() < 16 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "LoginFinished packet too short for session_id".to_string(),
            ));
        }
        let session_hi = buf.get_u64();
        let session_lo = buf.get_u64();
        let session_id = Uuid::from_u128(((session_hi as u128) << 64) | (session_lo as u128));

        Ok(Self {
            profile_id,
            username,
            properties,
            session_id,
        })
    }
}

/// Set compression packet
///
/// Ported from: ClientboundLoginCompressionPacket.java
/// Sent by the server to enable compression.
#[derive(Debug, Clone, Copy)]
pub struct ClientboundLoginCompressionPacket {
    /// Compression threshold (-1 to disable)
    pub threshold: i32,
}

impl ClientboundLoginCompressionPacket {
    pub fn new(threshold: i32) -> Self {
        Self { threshold }
    }
}

impl MinecraftPacket for ClientboundLoginCompressionPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.threshold);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        Ok(Self {
            threshold: read_varint(buf)?,
        })
    }
}

/// Custom query packet
///
/// Ported from: ClientboundCustomQueryPacket.java
/// Server sends custom query to client.
#[derive(Debug, Clone)]
pub struct ClientboundCustomQueryPacket {
    /// Transaction ID
    pub transaction_id: i32,
    /// Channel identifier
    pub channel: String,
    /// Query data
    pub data: Vec<u8>,
}

impl ClientboundCustomQueryPacket {
    pub fn new(transaction_id: i32, channel: String, data: Vec<u8>) -> Self {
        Self { transaction_id, channel, data }
    }
}

impl MinecraftPacket for ClientboundCustomQueryPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.transaction_id);
        write_string(buf, &self.channel);
        buf.put_slice(&self.data);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let transaction_id = read_varint(buf)?;
        let channel = read_string(buf)?;
        let data = buf.to_vec();
        Ok(Self { transaction_id, channel, data })
    }
}

#[cfg(test)]
mod login_finished_tests {
    use super::*;

    #[test]
    fn login_finished_round_trips_with_session_id() {
        let profile_id = Uuid::from_u128(0x0102_0304_0506_0708_090a_0b0c_0d0e_0f10);
        let session_id = Uuid::from_u128(0x1112_1314_1516_1718_191a_1b1c_1d1e_1f20);
        let packet = ClientboundLoginFinishedPacket::new(
            profile_id,
            "Notch".to_string(),
            vec![ProfileProperty {
                name: "textures".to_string(),
                value: "base64data".to_string(),
                signature: Some("sig".to_string()),
            }],
            session_id,
        );

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf);
        let mut frozen: Bytes = buf.freeze();
        let decoded = ClientboundLoginFinishedPacket::deserialize(&mut frozen)
            .expect("should decode");

        assert_eq!(decoded.profile_id, profile_id);
        assert_eq!(decoded.username, "Notch");
        assert_eq!(decoded.properties.len(), 1);
        assert_eq!(decoded.properties[0].name, "textures");
        assert_eq!(decoded.session_id, session_id);
        assert_eq!(frozen.remaining(), 0);
    }

    #[test]
    fn login_finished_session_id_is_distinct_from_profile_id() {
        let profile_id = Uuid::from_u128(1);
        let session_id = Uuid::from_u128(2);
        let packet = ClientboundLoginFinishedPacket::new(
            profile_id,
            "Steve".to_string(),
            vec![],
            session_id,
        );

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf);
        // 16 (profile UUID) + 6 ("Steve" string: 1 varint len + 5 bytes) + 1 (0 properties
        // varint) + 16 (session UUID) = 39 bytes.
        assert_eq!(buf.len(), 39);

        let mut frozen: Bytes = buf.freeze();
        let decoded = ClientboundLoginFinishedPacket::deserialize(&mut frozen)
            .expect("should decode");
        assert_ne!(decoded.profile_id, decoded.session_id);
    }
}
