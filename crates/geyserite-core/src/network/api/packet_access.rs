//! Reads and writes packets for typed packet channels
//!
//! Ported from: org/geysermc/geyser/network/message/BedrockPacketMessage.java
//! Ported from: org/geysermc/geyser/network/message/JavaPacketMessage.java
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/network/message

use std::any::{type_name, Any};
use std::marker::PhantomData;
use std::sync::Arc;

use bedrock_protocol_rs::packet::VersionedPacket;
use bytes::BytesMut;
use geyserite_api::network::message::PacketMessage;
use geyserite_api::network::ProtocolState as ApiState;
use geyserite_api::{BoxError, MessageDirection, PacketAccess, PacketChannel, PacketContext, PacketData};
use geyserite_protocol_java::minecraft_codec::MINECRAFT_CODEC;
use geyserite_protocol_java::{MinecraftPacket, ProtocolState};

use crate::network::java_packet;

/// A channel for one type of packet of Bedrock Edition
///
/// `bedrock` of the class PacketChannel
pub fn bedrock_channel<P: VersionedPacket + Send + 'static>(extension_id: &str) -> PacketChannel<P> {
    PacketChannel::new(extension_id, false, Arc::new(BedrockPackets::<P>(PhantomData)))
}

/// A channel for one type of packet of Java Edition
///
/// `java` of the class PacketChannel
pub fn java_channel<P: MinecraftPacket>(extension_id: &str) -> PacketChannel<P> {
    PacketChannel::new(extension_id, true, Arc::new(JavaPackets::<P>(PhantomData)))
}

/// A channel for all packets of Bedrock Edition, `BedrockPacket.class` in Java
pub fn any_bedrock_channel(extension_id: &str) -> PacketChannel<PacketData> {
    PacketChannel::new(extension_id, false, Arc::new(AnyPackets))
}

/// A channel for all packets of Java Edition, `MinecraftPacket.class` in Java
pub fn any_java_channel(extension_id: &str) -> PacketChannel<PacketData> {
    PacketChannel::new(extension_id, true, Arc::new(AnyPackets))
}

pub(super) fn core_state(state: ApiState) -> ProtocolState {
    match state {
        ApiState::Handshake => ProtocolState::Handshake,
        ApiState::Game => ProtocolState::Game,
        ApiState::Status => ProtocolState::Status,
        ApiState::Login => ProtocolState::Login,
        ApiState::Configuration => ProtocolState::Configuration,
    }
}

pub(super) fn api_state(state: ProtocolState) -> ApiState {
    match state {
        ProtocolState::Handshake => ApiState::Handshake,
        ProtocolState::Game => ApiState::Game,
        ProtocolState::Status => ApiState::Status,
        ProtocolState::Login => ApiState::Login,
        ProtocolState::Configuration => ApiState::Configuration,
    }
}

fn typed<T: 'static>(value: &dyn Any) -> Result<&T, BoxError> {
    value.downcast_ref().ok_or_else(|| format!("this is no {}", type_name::<T>()).into())
}

fn write_changed<P: 'static>(
    access: &impl PacketAccess,
    message: &dyn Any,
    context: &PacketContext,
) -> Result<Option<PacketData>, BoxError> {
    let message = typed::<PacketMessage<P>>(message)?;
    message.is_changed().then(|| access.write(message.packet(), context)).transpose()
}

struct BedrockPackets<P>(PhantomData<fn() -> P>);

impl<P: VersionedPacket + Send + 'static> PacketAccess for BedrockPackets<P> {
    fn matches(&self, id: i32, _: &PacketContext) -> bool {
        P::packet_id() as i32 == id
    }

    fn read(&self, packet: &PacketData, context: &PacketContext) -> Result<Box<dyn Any + Send>, BoxError> {
        let packet = P::deserialize(&mut packet.data.clone(), context.bedrock_protocol)?;
        Ok(Box::new(PacketMessage::new(packet)))
    }

    fn write_changed(&self, message: &dyn Any, context: &PacketContext) -> Result<Option<PacketData>, BoxError> {
        write_changed::<P>(self, message, context)
    }

    fn write(&self, packet: &dyn Any, context: &PacketContext) -> Result<PacketData, BoxError> {
        let mut data = BytesMut::new();
        typed::<P>(packet)?.serialize(&mut data, context.bedrock_protocol)?;
        Ok(PacketData { id: P::packet_id() as i32, data: data.freeze() })
    }
}

struct JavaPackets<P>(PhantomData<fn() -> P>);

impl<P: MinecraftPacket> JavaPackets<P> {
    fn id(context: &PacketContext) -> Option<i32> {
        let packets = MINECRAFT_CODEC.get_registry(core_state(context.java_state))?;
        match context.direction {
            MessageDirection::Clientbound => packets.get_clientbound_id::<P>(),
            MessageDirection::Serverbound => packets.get_serverbound_id::<P>(),
        }
    }
}

impl<P: MinecraftPacket> PacketAccess for JavaPackets<P> {
    fn matches(&self, id: i32, context: &PacketContext) -> bool {
        Self::id(context) == Some(id)
    }

    fn read(&self, packet: &PacketData, _: &PacketContext) -> Result<Box<dyn Any + Send>, BoxError> {
        Ok(Box::new(PacketMessage::new(java_packet::read::<P>(&mut packet.data.clone())?)))
    }

    fn write_changed(&self, message: &dyn Any, context: &PacketContext) -> Result<Option<PacketData>, BoxError> {
        write_changed::<P>(self, message, context)
    }

    fn write(&self, packet: &dyn Any, context: &PacketContext) -> Result<PacketData, BoxError> {
        let id = Self::id(context).ok_or_else(|| {
            format!(
                "there is no {} {} in the {} protocol state",
                context.direction,
                type_name::<P>(),
                context.java_state
            )
        })?;
        let mut data = BytesMut::new();
        typed::<P>(packet)?.serialize(&mut data);
        Ok(PacketData { id, data: data.freeze() })
    }
}

struct AnyPackets;

impl PacketAccess for AnyPackets {
    fn matches(&self, _: i32, _: &PacketContext) -> bool {
        true
    }

    fn read(&self, packet: &PacketData, _: &PacketContext) -> Result<Box<dyn Any + Send>, BoxError> {
        Ok(Box::new(PacketMessage::new(packet.clone())))
    }

    fn write_changed(&self, message: &dyn Any, context: &PacketContext) -> Result<Option<PacketData>, BoxError> {
        write_changed::<PacketData>(self, message, context)
    }

    fn write(&self, packet: &dyn Any, _: &PacketContext) -> Result<PacketData, BoxError> {
        typed::<PacketData>(packet).cloned()
    }
}
