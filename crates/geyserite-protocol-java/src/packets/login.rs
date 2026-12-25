//! Login state packets
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/packet/login/
//! Link: https://github.com/GeyserMC/MCProtocolLib/tree/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/packet/login
//!
//! These packets are used during the login phase of the Minecraft protocol.

use bytes::{Buf, BufMut, Bytes, BytesMut};
use uuid::Uuid;

use super::wire::{packet, Bool, Long, Text, VarInt, Wire};
use crate::error::{JavaProtocolError, Result};
use crate::packet::{
    read_byte_array_max, read_list, read_nullable, read_string, read_string_max, read_uuid,
    read_varint, rest, write_byte_array, write_list, write_nullable, write_string, write_uuid,
    write_varint,
};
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
        write_uuid(buf, self.profile_id);
    }
}

impl MinecraftPacket for ServerboundLoginHelloPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let username = read_string(buf)?;
        let profile_id = read_uuid(buf)?;
        Ok(Self { username, profile_id })
    }
}

/// An X25519 key in X.509 format
///
/// Ported from: `MinecraftTypes.readX509XDHPublicKey`
pub struct X25519Key;

impl X25519Key {
    /// Everything in front of the key itself, which is always the same
    const PREFIX: [u8; 12] = [0x30, 0x2A, 0x30, 0x05, 0x06, 0x03, 0x2B, 0x65, 0x6E, 0x03, 0x21, 0];

    pub fn encode(key: &[u8; 32]) -> Vec<u8> {
        [&Self::PREFIX[..], key].concat()
    }
}

impl Wire for X25519Key {
    type Value = [u8; 32];

    fn read(buf: &mut Bytes) -> Result<[u8; 32]> {
        read_byte_array_max(buf, 384)?
            .strip_prefix(&Self::PREFIX)
            .and_then(|key| key.try_into().ok())
            .ok_or_else(|| JavaProtocolError::Decoding("Malformed public X25519 key".to_string()))
    }

    fn write(buf: &mut BytesMut, value: &[u8; 32]) {
        write_byte_array(buf, &Self::encode(value));
    }
}

/// Proves that the key belongs to the one who sends it
pub struct KeySignature;

impl Wire for KeySignature {
    type Value = [u8; 32];

    fn read(buf: &mut Bytes) -> Result<[u8; 32]> {
        let mut signature = [0; 32];
        buf.try_copy_to_slice(&mut signature)?;
        Ok(signature)
    }

    fn write(buf: &mut BytesMut, value: &[u8; 32]) {
        buf.put_slice(value);
    }
}

packet! {
    /// The key of the client, the answer to `ClientboundKeyPacket`
    ///
    /// Ported from: org/geysermc/mcprotocollib/protocol/packet/login/serverbound/ServerboundKeyPacket.java
    struct ServerboundKeyPacket { client_key: X25519Key, signature: KeySignature }

    /// Everything the client sends after this uses the options of `ClientboundApplyOptionsPacket`
    ///
    /// Ported from: org/geysermc/mcprotocollib/protocol/packet/login/serverbound/ServerboundOptionsAppliedPacket.java
    struct ServerboundOptionsAppliedPacket {}

    /// The key of the server
    ///
    /// Ported from: org/geysermc/mcprotocollib/protocol/packet/login/clientbound/ClientboundKeyPacket.java
    struct ClientboundKeyPacket {
        salt: Long,
        server_id: Text<20>,
        public_key: X25519Key,
        /// Whether the client has to log in to the session server
        should_authenticate: Bool,
    }

    /// The size from which on packets are compressed, once the options are applied
    ///
    /// Ported from: org/geysermc/mcprotocollib/protocol/packet/login/clientbound/ClientboundSetupCompressionPacket.java
    struct ClientboundSetupCompressionPacket { threshold: VarInt }

    /// Everything the server sends after this uses the options
    ///
    /// Ported from: org/geysermc/mcprotocollib/protocol/packet/login/clientbound/ClientboundApplyOptionsPacket.java
    struct ClientboundApplyOptionsPacket { options: ConnectionOptions }
}

/// What a connection starts to use from now on
///
/// Ported from: org/geysermc/mcprotocollib/protocol/packet/login/clientbound/ConnectionOptionsPacket.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ConnectionOptions(pub i8);

impl ConnectionOptions {
    pub const ENCRYPTION: i8 = 1;
    pub const COMPRESSION: i8 = 2;

    pub fn encryption(self) -> bool {
        self.0 & Self::ENCRYPTION != 0
    }

    pub fn compression(self) -> bool {
        self.0 & Self::COMPRESSION != 0
    }
}

impl Wire for ConnectionOptions {
    type Value = Self;

    fn read(buf: &mut Bytes) -> Result<Self> {
        Ok(Self(buf.try_get_i8()?))
    }

    fn write(buf: &mut BytesMut, value: &Self) {
        buf.put_i8(value.0);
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
    const MAX_REASON_LENGTH: usize = 262_144;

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
            reason: read_string_max(buf, Self::MAX_REASON_LENGTH)?,
        })
    }
}

/// Login success packet
///
/// Ported from: ClientboundLoginFinishedPacket.java
/// Sent by the server to indicate successful login.
#[derive(Debug, Clone)]
pub struct ClientboundLoginFinishedPacket {
    /// Player UUID
    pub profile_id: Uuid,
    /// Player username
    pub username: String,
    /// Profile properties (skin, cape, etc.)
    pub properties: Vec<ProfileProperty>,
    pub session_id: Uuid,
    /// What the connection uses from the next packet on
    pub options: ConnectionOptions,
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
        options: ConnectionOptions,
    ) -> Self {
        Self {
            profile_id,
            username,
            properties,
            session_id,
            options,
        }
    }
}

impl MinecraftPacket for ClientboundLoginFinishedPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_uuid(buf, self.profile_id);
        write_string(buf, &self.username);
        write_list(buf, &self.properties, |buf, property| {
            write_string(buf, &property.name);
            write_string(buf, &property.value);
            write_nullable(buf, property.signature.as_deref(), write_string);
        });
        write_uuid(buf, self.session_id);
        ConnectionOptions::write(buf, &self.options);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let profile_id = read_uuid(buf)?;
        let username = read_string(buf)?;
        let properties = read_list(buf, |buf| {
            Ok(ProfileProperty {
                name: read_string(buf)?,
                value: read_string(buf)?,
                signature: read_nullable(buf, read_string)?,
            })
        })?;
        let session_id = read_uuid(buf)?;
        let options = ConnectionOptions::read(buf)?;

        Ok(Self {
            profile_id,
            username,
            properties,
            session_id,
            options,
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
        let data = rest(buf);
        Ok(Self { transaction_id, channel, data })
    }
}
