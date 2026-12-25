//! What extensions listen to and send on: plugin messages and packets
//!
//! Ported from: org/geysermc/geyser/api/network/NetworkChannel.java
//! Ported from: org/geysermc/geyser/api/network/PacketChannel.java
//! Ported from: org/geysermc/geyser/api/network/RawPacketChannel.java
//! Ported from: org/geysermc/geyser/network/BaseNetworkChannel.java
//! Ported from: org/geysermc/geyser/network/ExtensionNetworkChannel.java
//! Ported from: org/geysermc/geyser/network/ExternalNetworkChannel.java
//! Ported from: org/geysermc/geyser/network/PacketChannelImpl.java
//! Ported from: org/geysermc/geyser/network/RawPacketChannelImpl.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/network/NetworkChannel.java

use std::any::{type_name, Any, TypeId};
use std::fmt;
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;
use std::ops::Deref;
use std::sync::Arc;

use super::{BoxError, MessageDirection, ProtocolState};
use crate::util::{Identifier, IdentifierError};

/// The type of the messages of a channel, `Class<?>` in Java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MessageType {
    id: TypeId,
    name: &'static str,
}

impl MessageType {
    pub fn of<M: 'static>() -> Self {
        Self { id: TypeId::of::<M>(), name: type_name::<M>() }
    }

    pub fn id(self) -> TypeId {
        self.id
    }

    /// The name without its module, which names a handler that has no tag
    pub fn simple_name(self) -> &'static str {
        let name = self.name.split('<').next().unwrap_or(self.name);
        name.rsplit("::").next().unwrap_or(name)
    }
}

impl fmt::Display for MessageType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name)
    }
}

/// The connection a packet is on, which decides how it is read
#[derive(Debug, Clone, Copy)]
pub struct PacketContext {
    pub direction: MessageDirection,
    pub java_state: ProtocolState,
    /// The version whose format packets of Bedrock have. The protocol version of the client, but 2169 for
    /// 26.40 to 26.43, which share 2168 with 26.44 and not its format of removed scores.
    pub bedrock_protocol: i32,
}

/// A packet as it is on the wire, without its id
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PacketData {
    pub id: i32,
    pub data: bytes::Bytes,
}

/// Knows how to read and write the packets of a [`PacketChannel`].
///
/// This crate knows no packets. `geyserite_core::network::api` has the channels for all of them.
pub trait PacketAccess: Send + Sync {
    /// Whether the channel is for the packet with this id
    fn matches(&self, id: i32, context: &PacketContext) -> bool;

    /// Reads a packet into a [`super::message::PacketMessage`]
    fn read(&self, packet: &PacketData, context: &PacketContext) -> Result<Box<dyn Any + Send>, BoxError>;

    /// Writes the packet of a [`super::message::PacketMessage`], or gives `None` if no handler touched it
    fn write_changed(&self, message: &dyn Any, context: &PacketContext) -> Result<Option<PacketData>, BoxError>;

    /// Writes a packet itself
    fn write(&self, packet: &dyn Any, context: &PacketContext) -> Result<PacketData, BoxError>;
}

#[derive(Clone)]
pub enum ChannelKind {
    /// Plugin messages, which are called custom payloads in the protocol
    Plugin,
    /// Packets that are read into their own type
    Packet { java: bool, access: Arc<dyn PacketAccess> },
    /// Packets that an extension reads itself. Java packet ids are only unique within a state.
    RawPacket { java: bool, state: Option<ProtocolState>, packet_id: i32 },
}

/// A channel for messages between the client, the server and extensions.
///
/// Channels for the same traffic are equal, whichever extension or message type they are from:
/// plugin channels with the same identifier, and packet channels for the same packet. Their
/// handlers share one pipeline.
#[derive(Clone)]
pub struct NetworkChannel {
    identifier: Identifier,
    message_type: MessageType,
    kind: ChannelKind,
}

impl NetworkChannel {
    /// A channel for plugin messages. The namespace is the id of the extension that owns the
    /// channel, or whatever a plugin or mod on the server uses.
    pub fn of<M: 'static>(namespace: &str, channel: &str) -> Result<Self, IdentifierError> {
        Ok(Self::of_identifier::<M>(Identifier::new(namespace, channel)?))
    }

    pub fn of_identifier<M: 'static>(identifier: Identifier) -> Self {
        Self { identifier, message_type: MessageType::of::<M>(), kind: ChannelKind::Plugin }
    }

    /// A channel for a Bedrock packet that the extension reads itself
    pub fn raw_bedrock<M: 'static>(extension_id: &str, packet_id: u32) -> Self {
        Self {
            identifier: Identifier::of_extension(extension_id, format!("bedrock_raw_packet_{packet_id}")),
            message_type: MessageType::of::<M>(),
            kind: ChannelKind::RawPacket { java: false, state: None, packet_id: packet_id as i32 },
        }
    }

    /// A channel for a Java packet that the extension reads itself. It only matches packets while
    /// the connection is in the given state, and sending over it in another state fails.
    pub fn raw_java<M: 'static>(extension_id: &str, state: ProtocolState, packet_id: i32) -> Self {
        let path = format!("java_raw_packet_{}_{packet_id}", state.to_string().to_lowercase());
        Self {
            identifier: Identifier::of_extension(extension_id, path),
            message_type: MessageType::of::<M>(),
            kind: ChannelKind::RawPacket { java: true, state: Some(state), packet_id },
        }
    }

    pub fn identifier(&self) -> &Identifier {
        &self.identifier
    }

    pub fn message_type(&self) -> MessageType {
        self.message_type
    }

    pub fn kind(&self) -> &ChannelKind {
        &self.kind
    }

    /// Whether this channel is for packets instead of plugin messages
    pub fn is_packet(&self) -> bool {
        !matches!(self.kind, ChannelKind::Plugin)
    }

    /// Whether this channel is for packets of Java Edition instead of Bedrock Edition. Plugin
    /// messages are always from Java Edition.
    pub fn is_java(&self) -> bool {
        match self.kind {
            ChannelKind::Plugin => true,
            ChannelKind::Packet { java, .. } | ChannelKind::RawPacket { java, .. } => java,
        }
    }

    /// Who is to blame for the channel
    pub fn source(&self) -> Option<&str> {
        Some(self.identifier.namespace()).filter(|namespace| !namespace.trim().is_empty())
    }
}

impl PartialEq for NetworkChannel {
    fn eq(&self, other: &Self) -> bool {
        match (&self.kind, &other.kind) {
            (ChannelKind::Plugin, ChannelKind::Plugin) => self.identifier == other.identifier,
            (ChannelKind::Packet { java, .. }, ChannelKind::Packet { java: other_java, .. }) => {
                java == other_java && self.message_type == other.message_type
            }
            (
                ChannelKind::RawPacket { java, state, packet_id },
                ChannelKind::RawPacket { java: other_java, state: other_state, packet_id: other_id },
            ) => java == other_java && state == other_state && packet_id == other_id,
            _ => false,
        }
    }
}

impl Eq for NetworkChannel {}

impl Hash for NetworkChannel {
    fn hash<H: Hasher>(&self, hasher: &mut H) {
        match &self.kind {
            ChannelKind::Plugin => self.identifier.hash(hasher),
            ChannelKind::Packet { java, .. } => (java, self.message_type).hash(hasher),
            ChannelKind::RawPacket { java, state, packet_id } => (java, state, packet_id).hash(hasher),
        }
    }
}

impl fmt::Debug for NetworkChannel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "NetworkChannel({}, {})", self.identifier, self.message_type)
    }
}

/// A channel whose handlers get the packet itself
pub struct PacketChannel<P> {
    channel: NetworkChannel,
    packet: PhantomData<fn() -> P>,
}

impl<P: 'static> PacketChannel<P> {
    /// Use `bedrock_channel` and `java_channel` of `geyserite_core::network::api`, which know how to
    /// read the packets
    pub fn new(extension_id: &str, java: bool, access: Arc<dyn PacketAccess>) -> Self {
        let message_type = MessageType::of::<P>();
        let edition = if java { "java" } else { "bedrock" };
        let path = format!("{edition}_packet_{}", message_type.simple_name());
        let channel = NetworkChannel {
            identifier: Identifier::of_extension(extension_id, path),
            message_type,
            kind: ChannelKind::Packet { java, access },
        };
        Self { channel, packet: PhantomData }
    }
}

impl<P> Clone for PacketChannel<P> {
    fn clone(&self) -> Self {
        Self { channel: self.channel.clone(), packet: PhantomData }
    }
}

impl<P> Deref for PacketChannel<P> {
    type Target = NetworkChannel;

    fn deref(&self) -> &NetworkChannel {
        &self.channel
    }
}
