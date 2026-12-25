//! The constants, addresses and offline messages of RakNet.
//!
//! Ported from: org/cloudburstmc/netty/channel/raknet/RakConstants.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/transport-raknet/src/main/java/org/cloudburstmc/netty/channel/raknet/RakConstants.java

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV6};
use std::time::Duration;

use bytes::{Buf, BufMut, Bytes, BytesMut};

/// The RakNet version of every supported Bedrock version.
pub const PROTOCOL_VERSION: u8 = 11;
pub const MINIMUM_MTU: u16 = 576;
pub const MAXIMUM_MTU: u16 = 1400;
pub const ORDERING_CHANNELS: usize = 16;
pub const ENCAPSULATED_HEADER_SIZE: usize = 28;
/// Most parts a sent message is split into.
pub const MAXIMUM_SPLIT_COUNT: usize = 2048;
/// Most parts a received message may be split into.
pub const MAXIMUM_RECEIVED_SPLIT_COUNT: usize = 8192;
pub const UDP_HEADER_SIZE: usize = 8;
pub const DATAGRAM_HEADER_SIZE: usize = 4;
pub const SESSION_TIMEOUT: Duration = Duration::from_secs(10);
/// Datagrams one address may send within 10 ms.
pub const DEFAULT_PACKET_LIMIT: u32 = 120;
/// Datagrams all addresses together may send within 10 ms.
pub const DEFAULT_GLOBAL_PACKET_LIMIT: u32 = 100_000;
/// Reliable messages in flight before new ones wait, as a Bedrock client drops what runs further ahead.
pub const RELIABLE_WINDOW_SIZE: usize = 4096;
/// Split messages in flight before new ones wait, as a Bedrock client reassembles no more at once.
pub const MAXIMUM_SPLITS_IN_FLIGHT: usize = 256;

pub(crate) const FLAG_VALID: u8 = 0x80;
pub(crate) const FLAG_ACK: u8 = 0x40;
pub(crate) const FLAG_NACK: u8 = 0x20;
pub(crate) const FLAG_SPLIT: u8 = 0x10;
pub(crate) const FLAG_CONTINUOUS_SEND: u8 = 0x08;
pub(crate) const FLAG_NEEDS_B_AND_AS: u8 = 0x04;

pub mod id {
    pub const CONNECTED_PING: u8 = 0x00;
    pub const UNCONNECTED_PING: u8 = 0x01;
    pub const CONNECTED_PONG: u8 = 0x03;
    pub const OPEN_CONNECTION_REQUEST_1: u8 = 0x05;
    pub const OPEN_CONNECTION_REPLY_1: u8 = 0x06;
    pub const OPEN_CONNECTION_REQUEST_2: u8 = 0x07;
    pub const OPEN_CONNECTION_REPLY_2: u8 = 0x08;
    pub const CONNECTION_REQUEST: u8 = 0x09;
    pub const CONNECTION_REQUEST_ACCEPTED: u8 = 0x10;
    pub const CONNECTION_REQUEST_FAILED: u8 = 0x11;
    pub const ALREADY_CONNECTED: u8 = 0x12;
    pub const NEW_INCOMING_CONNECTION: u8 = 0x13;
    pub const NO_FREE_INCOMING_CONNECTIONS: u8 = 0x14;
    pub const DISCONNECTION_NOTIFICATION: u8 = 0x15;
    pub const CONNECTION_BANNED: u8 = 0x17;
    pub const INCOMPATIBLE_PROTOCOL_VERSION: u8 = 0x19;
    pub const IP_RECENTLY_CONNECTED: u8 = 0x1a;
    pub const UNCONNECTED_PONG: u8 = 0x1c;
}

/// Sets offline messages apart from everything else.
pub const MAGIC: [u8; 16] = [
    0x00, 0xff, 0xff, 0x00, 0xfe, 0xfe, 0xfe, 0xfe, 0xfd, 0xfd, 0xfd, 0xfd, 0x12, 0x34, 0x56, 0x78,
];

const AF_INET6: u16 = 23;

/// What a message is guaranteed on its way. The numbers are those on the wire.
///
/// Ported from: org/cloudburstmc/netty/channel/raknet/RakReliability.java
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Reliability {
    Unreliable,
    UnreliableSequenced,
    Reliable,
    ReliableOrdered,
    ReliableSequenced,
    UnreliableWithAckReceipt,
    UnreliableSequencedWithAckReceipt,
    ReliableWithAckReceipt,
}

impl Reliability {
    pub(crate) fn from_flags(flags: u8) -> Self {
        match flags >> 5 {
            0 => Self::Unreliable,
            1 => Self::UnreliableSequenced,
            2 => Self::Reliable,
            3 => Self::ReliableOrdered,
            4 => Self::ReliableSequenced,
            5 => Self::UnreliableWithAckReceipt,
            6 => Self::UnreliableSequencedWithAckReceipt,
            _ => Self::ReliableWithAckReceipt,
        }
    }

    pub fn is_reliable(self) -> bool {
        matches!(
            self,
            Self::Reliable | Self::ReliableOrdered | Self::ReliableSequenced | Self::ReliableWithAckReceipt
        )
    }

    pub fn is_ordered(self) -> bool {
        self == Self::ReliableOrdered
    }

    pub fn is_sequenced(self) -> bool {
        matches!(
            self,
            Self::UnreliableSequenced | Self::ReliableSequenced | Self::UnreliableSequencedWithAckReceipt
        )
    }

    /// Bytes its indices take in the header of a message.
    pub(crate) fn header_size(self) -> usize {
        let mut size = 0;
        if self.is_reliable() {
            size += 3;
        }
        if self.is_sequenced() {
            size += 3;
        }
        if self.is_ordered() || self.is_sequenced() {
            size += 4;
        }
        size
    }

    /// What a message needs once it is split, as losing one part would lose it all.
    pub(crate) fn for_split(self) -> Self {
        match self {
            Self::Unreliable => Self::Reliable,
            Self::UnreliableSequenced => Self::ReliableSequenced,
            Self::UnreliableWithAckReceipt => Self::ReliableWithAckReceipt,
            other => other,
        }
    }
}

/// A message ended early or holds a value that cannot be.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct Malformed(pub &'static str);

/// Reads that fail instead of panicking when the bytes run out.
pub(crate) trait ReadExt {
    fn need(&self, bytes: usize) -> Result<(), Malformed>;
    fn u8(&mut self) -> Result<u8, Malformed>;
    fn u16(&mut self) -> Result<u16, Malformed>;
    fn u24_le(&mut self) -> Result<u32, Malformed>;
    fn u32(&mut self) -> Result<u32, Malformed>;
    fn u64(&mut self) -> Result<u64, Malformed>;
    fn take_bytes(&mut self, length: usize) -> Result<Bytes, Malformed>;
    fn address(&mut self) -> Result<SocketAddr, Malformed>;
}

impl ReadExt for Bytes {
    fn need(&self, bytes: usize) -> Result<(), Malformed> {
        if self.len() < bytes {
            return Err(Malformed("message ends early"));
        }
        Ok(())
    }

    fn u8(&mut self) -> Result<u8, Malformed> {
        self.need(1)?;
        Ok(self.get_u8())
    }

    fn u16(&mut self) -> Result<u16, Malformed> {
        self.need(2)?;
        Ok(self.get_u16())
    }

    fn u24_le(&mut self) -> Result<u32, Malformed> {
        self.need(3)?;
        Ok(self.get_uint_le(3) as u32)
    }

    fn u32(&mut self) -> Result<u32, Malformed> {
        self.need(4)?;
        Ok(self.get_u32())
    }

    fn u64(&mut self) -> Result<u64, Malformed> {
        self.need(8)?;
        Ok(self.get_u64())
    }

    fn take_bytes(&mut self, length: usize) -> Result<Bytes, Malformed> {
        self.need(length)?;
        Ok(self.split_to(length))
    }

    /// Ported from: org/cloudburstmc/netty/util/RakUtils.java
    fn address(&mut self) -> Result<SocketAddr, Malformed> {
        match self.u8()? {
            4 => {
                let flipped = self.u32()?;
                Ok(SocketAddr::from((Ipv4Addr::from(!flipped), self.u16()?)))
            }
            6 => {
                self.need(28)?;
                self.advance(2); // Family
                let port = self.get_u16();
                self.advance(4); // Flow information
                let ip = Ipv6Addr::from(self.get_u128());
                let scope = self.get_u32();
                Ok(SocketAddrV6::new(ip, port, 0, scope).into())
            }
            _ => Err(Malformed("unknown address type")),
        }
    }
}

/// Ported from: org/cloudburstmc/netty/util/RakUtils.java
pub(crate) fn write_address(out: &mut BytesMut, address: SocketAddr) {
    match address {
        SocketAddr::V4(address) => {
            out.put_u8(4);
            out.put_u32(!u32::from(*address.ip()));
            out.put_u16(address.port());
        }
        SocketAddr::V6(address) => {
            out.put_u8(6);
            out.put_u16_le(AF_INET6);
            out.put_u16(address.port());
            out.put_u32(0);
            out.put_u128(u128::from(*address.ip()));
            out.put_u32(address.scope_id());
        }
    }
}

/// The start of an offline message.
pub(crate) fn offline(id: u8) -> BytesMut {
    let mut out = BytesMut::with_capacity(64);
    out.put_u8(id);
    out.put_slice(&MAGIC);
    out
}

pub(crate) fn ip_header_size(ip: IpAddr) -> usize {
    match ip {
        IpAddr::V4(_) => 20,
        IpAddr::V6(_) => 40,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_survive_the_wire() {
        for (address, length) in [("203.0.113.7:19132", 7), ("[2001:db8::1]:40123", 29)] {
            let address: SocketAddr = address.parse().unwrap();
            let mut out = BytesMut::new();
            write_address(&mut out, address);
            assert_eq!(out.len(), length);
            assert_eq!(out.freeze().address(), Ok(address));
        }
        assert!(Bytes::from_static(&[4, 1, 2]).address().is_err());
        assert!(Bytes::from_static(&[5; 40]).address().is_err());
    }
}
