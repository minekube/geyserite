//! Sends messages and packets on the connections of a player
//!
//! Ported from: org/geysermc/geyser/api/network/Network.java
//! Ported from: org/geysermc/geyser/api/network/MessageDirection.java
//! Ported from: org/geysermc/geyser/api/network/MessageFlag.java
//! Ported from: org/geysermc/geyser/api/network/PacketFlag.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/network/Network.java

use std::any::Any;
use std::fmt;

use super::message::{Message, MessageBuffer};
use super::{BoxError, JavaState, MessageType, NetworkApiError, NetworkChannel, PacketChannel};

/// Where a message goes. Extensions can send in both directions, so not everything that is
/// clientbound is from the server.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MessageDirection {
    Clientbound,
    Serverbound,
}

impl fmt::Display for MessageDirection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Clientbound => "clientbound",
            Self::Serverbound => "serverbound",
        })
    }
}

/// How to send a packet
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PacketFlag {
    /// Not in a batch with other packets. Only for packets to the Bedrock client.
    Immediate,
}

/// Something to send, without its type
pub enum OutgoingMessage<'a> {
    /// The packet of a [`PacketChannel`]
    Packet(&'a dyn Any),
    /// A message that writes itself into the buffer of its codec
    Message {
        message_type: MessageType,
        message: &'a dyn Any,
        encode: &'a dyn Fn(&mut dyn Any) -> Result<(), BoxError>,
    },
}

/// The network of one player
///
/// On a thread of an extension, what it sends can overtake what the thread sent before with other
/// methods of the connection, for example a toast. In a handler everything stays in order.
pub trait Network: Send + Sync {
    /// The state of the connection to the Java server
    fn java_state(&self) -> JavaState;

    /// Every channel that has a handler
    fn registered_channels(&self) -> Vec<NetworkChannel>;

    /// What `send` and `send_packet` call
    fn send_outgoing(
        &self,
        channel: &NetworkChannel,
        message: OutgoingMessage<'_>,
        direction: MessageDirection,
        flags: &[PacketFlag],
    ) -> Result<(), NetworkApiError>;
}

impl dyn Network + '_ {
    /// Sends a message. Plugin messages can only be sent to the server, and only on a channel that
    /// was registered with this type of message.
    pub fn send<B: MessageBuffer, M: Message<B>>(
        &self,
        channel: &NetworkChannel,
        message: &M,
        direction: MessageDirection,
        flags: &[PacketFlag],
    ) -> Result<(), NetworkApiError> {
        let encode = |buffer: &mut dyn Any| match buffer.downcast_mut::<B>() {
            Some(buffer) => message.encode(buffer),
            None => Err("the message is for the buffer of another codec".into()),
        };
        let message = OutgoingMessage::Message { message_type: MessageType::of::<M>(), message, encode: &encode };
        self.send_outgoing(channel, message, direction, flags)
    }

    /// Sends a packet. It passes the handlers of all extensions, also of the one that sends it.
    pub fn send_packet<P: 'static>(
        &self,
        channel: &PacketChannel<P>,
        packet: &P,
        direction: MessageDirection,
        flags: &[PacketFlag],
    ) -> Result<(), NetworkApiError> {
        self.send_outgoing(channel, OutgoingMessage::Packet(packet), direction, flags)
    }
}
