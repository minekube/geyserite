//! Messages and how they are read, written and handled
//!
//! Ported from: org/geysermc/geyser/api/network/message/Message.java
//! Ported from: org/geysermc/geyser/api/network/message/MessageBuffer.java
//! Ported from: org/geysermc/geyser/api/network/message/MessageFactory.java
//! Ported from: org/geysermc/geyser/api/network/message/MessageHandler.java
//! Ported from: org/geysermc/geyser/api/network/message/MessagePriority.java
//! Link: https://github.com/GeyserMC/Geyser/tree/master/api/src/main/java/org/geysermc/geyser/api/network/message

mod byte_buf;
mod codec;
mod data_type;

pub use byte_buf::{ByteBufCodec, ByteBufMessageBuffer};
pub use codec::MessageCodec;
pub use data_type::*;

use std::borrow::Borrow;

use super::BoxError;

/// Something that can be sent. `B` is the buffer of the codec that its channel uses.
pub trait Message<B: MessageBuffer = ByteBufMessageBuffer>: Send + 'static {
    fn encode(&self, buffer: &mut B) -> Result<(), BoxError>;
}

/// Holds the bytes of a message
pub trait MessageBuffer: Send + 'static {
    fn read<D: DataType>(&mut self, data_type: &D) -> Result<D::Value, BoxError>;

    fn write<D: DataType>(&mut self, data_type: &D, value: impl Borrow<D::Value>);

    /// Takes everything out of the buffer
    fn serialize(&mut self) -> Vec<u8>;

    /// How many bytes are left
    fn length(&self) -> usize;
}

/// Reads a message. Every function that takes the buffer is one.
pub trait MessageFactory<B, M>: Fn(&mut B) -> Result<M, BoxError> + Send + Sync + 'static {}

impl<B, M, F: Fn(&mut B) -> Result<M, BoxError> + Send + Sync + 'static> MessageFactory<B, M> for F {}

/// What happens to a message after a handler had it
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandlerState {
    /// The handler took care of it. Nobody else gets the message.
    Handled,
    /// The message goes on
    Unhandled,
    /// The message goes on as the handler changed it
    Modified,
}

/// What a handler gives back. An error ends the message, and blames the extension.
///
/// Handlers are called on whichever thread the message passes through, and must not block. Packets
/// that are sent may come from any thread, which can hold locks on the state of the session. So work
/// that touches this state belongs into a task of its own.
pub type HandlerResult = Result<HandlerState, BoxError>;

/// A packet on its way through the handlers of a [`super::PacketChannel`]
#[derive(Debug)]
pub struct PacketMessage<P> {
    packet: P,
    changed: bool,
}

impl<P> PacketMessage<P> {
    pub fn new(packet: P) -> Self {
        Self { packet, changed: false }
    }

    pub fn packet(&self) -> &P {
        &self.packet
    }

    /// The packet to change it. The changes count whatever the handler gives back, like in Java,
    /// where everybody has the same object.
    pub fn packet_mut(&mut self) -> &mut P {
        self.changed = true;
        &mut self.packet
    }

    /// Continues with another packet instead of this one: `Ok(message.replace(packet))`
    pub fn replace(&mut self, packet: P) -> HandlerState {
        *self.packet_mut() = packet;
        HandlerState::Modified
    }

    /// Whether a handler may have changed the packet
    pub fn is_changed(&self) -> bool {
        self.changed
    }
}

/// When a handler gets a message, compared to the others
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum MessagePriority {
    First,
    Early,
    #[default]
    Normal,
    Late,
    Last,
}

impl MessagePriority {
    /// Higher means earlier
    pub fn value(self) -> i32 {
        match self {
            Self::First => 100,
            Self::Early => 50,
            Self::Normal => 0,
            Self::Late => -50,
            Self::Last => -100,
        }
    }

    /// The priority closest to a value
    pub fn of(value: i32) -> Self {
        match value {
            75.. => Self::First,
            25..75 => Self::Early,
            ..=-75 => Self::Last,
            -74..=-25 => Self::Late,
            _ => Self::Normal,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_has_the_closest_priority() {
        use MessagePriority::*;
        let expected = [(100, First), (75, First), (74, Early), (25, Early), (24, Normal), (-24, Normal)];
        for (value, priority) in expected.into_iter().chain([(-25, Late), (-74, Late), (-75, Last), (-100, Last)]) {
            assert_eq!(MessagePriority::of(value), priority, "{value}");
        }
        assert!([First, Early, Normal, Late, Last].map(MessagePriority::value).is_sorted_by(|a, b| a > b));
    }
}
