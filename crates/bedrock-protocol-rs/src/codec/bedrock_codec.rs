//! The packets of one version of the protocol
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/codec/BedrockCodec.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/codec/BedrockCodec.java

use std::any::TypeId;
use std::collections::HashMap;

use bytes::{Bytes, BytesMut};

use super::packets;
use crate::packet::{BedrockPacket, VersionedPacket};
use crate::types::{ProtocolError, ProtocolResult};

/// Who receives a packet
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PacketRecipient {
    Server,
    Client,
    Both,
}

/// One packet of a version
#[derive(Debug, Clone, Copy)]
pub struct PacketDefinition {
    pub id: u32,
    /// The Java class name without "Packet"
    pub name: &'static str,
    pub recipient: PacketRecipient,
    pub(super) packet: TypeId,
    decode: fn(&mut Bytes, i32) -> ProtocolResult<Box<dyn BedrockPacket>>,
    encode: fn(&dyn BedrockPacket, &mut BytesMut, i32) -> ProtocolResult<()>,
}

impl PacketDefinition {
    pub(super) fn new<P: BedrockPacket + VersionedPacket>(
        id: u32,
        class: &'static str,
        recipient: PacketRecipient,
    ) -> Self {
        Self {
            id,
            name: class.strip_suffix("Packet").unwrap_or(class),
            recipient,
            packet: TypeId::of::<P>(),
            decode: |buf, version| P::deserialize(buf, version).map(|packet| Box::new(packet) as _),
            encode: |packet, buf, version| match packet.as_any().downcast_ref::<P>() {
                Some(packet) => packet.serialize(buf, version),
                None => Err(ProtocolError::SerializeError("Wrong packet type".into())),
            },
        }
    }
}

/// All packets of a version, by id and by type
#[derive(Debug)]
pub struct BedrockCodec {
    pub protocol_version: i32,
    pub minecraft_version: &'static str,
    pub raknet_protocol_version: i32,
    by_id: Vec<Option<PacketDefinition>>,
    by_type: HashMap<TypeId, PacketDefinition>,
}

impl BedrockCodec {
    pub(super) fn new(protocol_version: i32, minecraft_version: &'static str, raknet_protocol_version: i32) -> Self {
        let definitions = packets::definitions(protocol_version);
        let mut by_id = vec![None; definitions.iter().map(|d| d.id as usize + 1).max().unwrap_or(0)];
        for definition in &definitions {
            by_id[definition.id as usize] = Some(*definition);
        }
        Self {
            protocol_version,
            minecraft_version,
            raknet_protocol_version,
            by_id,
            by_type: definitions.into_iter().map(|d| (d.packet, d)).collect(),
        }
    }

    /// Reads the packet with this id. The bytes behind it stay in `buf`.
    pub fn try_decode(&self, buf: &mut Bytes, id: u32) -> ProtocolResult<Box<dyn BedrockPacket>> {
        let definition = self.definition(id).ok_or(ProtocolError::UnknownPacket(id))?;
        (definition.decode)(buf, self.protocol_version)
    }

    pub fn try_encode(&self, buf: &mut BytesMut, packet: &dyn BedrockPacket) -> ProtocolResult<()> {
        let definition = self.by_type.get(&packet.as_any().type_id()).ok_or_else(|| {
            ProtocolError::SerializeError(format!("{} has no such packet: {packet:?}", self.protocol_version))
        })?;
        (definition.encode)(packet, buf, self.protocol_version)
    }

    pub fn definition(&self, id: u32) -> Option<&PacketDefinition> {
        self.by_id.get(id as usize)?.as_ref()
    }

    /// The id of a packet type, or nothing if this version doesn't have it
    pub fn packet_id<P: BedrockPacket>(&self) -> Option<u32> {
        self.by_type.get(&TypeId::of::<P>()).map(|d| d.id)
    }

    pub fn definitions(&self) -> impl Iterator<Item = &PacketDefinition> {
        self.by_id.iter().flatten()
    }
}
