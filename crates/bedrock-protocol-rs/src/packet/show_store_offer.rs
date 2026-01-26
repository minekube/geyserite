//! Show store offer packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ShowStoreOfferPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ShowStoreOfferPacket.java
//!
//! Packet ID: 91
//!
//! Displays a store offer to the player (marketplace content).

use bytes::{Buf, BufMut, Bytes, BytesMut};
use crate::packet::VersionedPacket;
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Store offer redirect type
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/StoreOfferRedirectType.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum StoreOfferRedirectType {
    #[default]
    Marketplace = 0,
    DressingRoom = 1,
    ThirdPartyServerPage = 2,
}

impl StoreOfferRedirectType {
    pub fn from_u8(value: u8) -> Self {
        match value {
            0 => Self::Marketplace,
            1 => Self::DressingRoom,
            2 => Self::ThirdPartyServerPage,
            _ => Self::Marketplace,
        }
    }
}

/// Packet ID: 91
///
/// Displays a store offer to the player.
///
/// ## Version History
/// - v291: offerId (String), shownToAll (bool)
/// - v630: Replaced shownToAll with redirectType enum
/// - v859: offerId is now serialized as UUID bytes instead of string
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/ShowStoreOfferPacket.java
#[derive(Debug, Clone, Default)]
pub struct ShowStoreOfferPacket {
    /// The offer ID (UUID string format)
    pub offer_id: String,

    /// Whether the offer is shown to all players (v291-v629)
    /// Deprecated since v630
    pub shown_to_all: bool,

    /// The redirect type (v630+)
    pub redirect_type: StoreOfferRedirectType,
}

impl ShowStoreOfferPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 91;

    /// Create a new ShowStoreOfferPacket (v291 style)
    pub fn new(offer_id: impl Into<String>, shown_to_all: bool) -> Self {
        Self {
            offer_id: offer_id.into(),
            shown_to_all,
            redirect_type: StoreOfferRedirectType::Marketplace,
        }
    }

    /// Create a new ShowStoreOfferPacket with redirect type (v630+ style)
    pub fn with_redirect(offer_id: impl Into<String>, redirect_type: StoreOfferRedirectType) -> Self {
        Self {
            offer_id: offer_id.into(),
            shown_to_all: false,
            redirect_type,
        }
    }
}

impl VersionedPacket for ShowStoreOfferPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        if version >= 859 {
            // v859+: offerId as UUID bytes (16 bytes, little-endian)
            write_uuid_from_string(buf, &self.offer_id)?;
            buf.put_u8(self.redirect_type as u8);
        } else if version >= 630 {
            // v630-v858: offerId as string, redirectType
            buf.write_string(&self.offer_id);
            buf.put_u8(self.redirect_type as u8);
        } else {
            // v291-v629: offerId as string, shownToAll
            buf.write_string(&self.offer_id);
            buf.put_u8(if self.shown_to_all { 1 } else { 0 });
        }
        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        if version >= 859 {
            // v859+: offerId as UUID bytes
            let offer_id = read_uuid_to_string(buf)?;
            if buf.remaining() < 1 {
                return Err(ProtocolError::BufferUnderflow);
            }
            let redirect_type = StoreOfferRedirectType::from_u8(buf.get_u8());
            Ok(Self {
                offer_id,
                shown_to_all: false,
                redirect_type,
            })
        } else if version >= 630 {
            // v630-v858: offerId as string, redirectType
            let offer_id = buf.read_string()?;
            if buf.remaining() < 1 {
                return Err(ProtocolError::BufferUnderflow);
            }
            let redirect_type = StoreOfferRedirectType::from_u8(buf.get_u8());
            Ok(Self {
                offer_id,
                shown_to_all: false,
                redirect_type,
            })
        } else {
            // v291-v629: offerId as string, shownToAll
            let offer_id = buf.read_string()?;
            if buf.remaining() < 1 {
                return Err(ProtocolError::BufferUnderflow);
            }
            let shown_to_all = buf.get_u8() != 0;
            Ok(Self {
                offer_id,
                shown_to_all,
                redirect_type: StoreOfferRedirectType::Marketplace,
            })
        }
    }
}

/// Write a UUID string as 16 bytes (little-endian longs)
///
/// Matches Java: helper.writeUuid() which writes mostSignificantBits first,
/// then leastSignificantBits, both as little-endian longs.
fn write_uuid_from_string(buf: &mut BytesMut, uuid_str: &str) -> Result<(), ProtocolError> {
    // Parse UUID string and write as little-endian bytes
    // UUID format: xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx
    let uuid_str = uuid_str.replace('-', "");
    if uuid_str.len() != 32 {
        // If invalid, write zeros
        buf.put_u64_le(0);
        buf.put_u64_le(0);
        return Ok(());
    }

    // Parse as two u64 values (most significant bits first in string)
    let most_significant = u64::from_str_radix(&uuid_str[0..16], 16).unwrap_or(0);
    let least_significant = u64::from_str_radix(&uuid_str[16..32], 16).unwrap_or(0);

    // Write as little-endian (matches Java: writeLongLE(most), writeLongLE(least))
    buf.put_u64_le(most_significant);
    buf.put_u64_le(least_significant);
    Ok(())
}

/// Read 16 bytes as a UUID string
///
/// Matches Java: helper.readUuid() which reads mostSignificantBits first,
/// then leastSignificantBits, both as little-endian longs.
/// Returns as new UUID(most, least)
fn read_uuid_to_string(buf: &mut Bytes) -> Result<String, ProtocolError> {
    if buf.remaining() < 16 {
        return Err(ProtocolError::BufferUnderflow);
    }

    // Read in same order as Java: mostSignificantBits first, then leastSignificantBits
    let most_significant = buf.get_u64_le();
    let least_significant = buf.get_u64_le();

    // Format as UUID string (standard format: 8-4-4-4-12)
    // most_significant contains: time_low (32) | time_mid (16) | version+time_hi (16)
    // least_significant contains: variant+clock_seq (16) | node (48)
    Ok(format!(
        "{:08x}-{:04x}-{:04x}-{:04x}-{:012x}",
        (most_significant >> 32) as u32,
        ((most_significant >> 16) & 0xFFFF) as u16,
        (most_significant & 0xFFFF) as u16,
        ((least_significant >> 48) & 0xFFFF) as u16,
        least_significant & 0xFFFFFFFFFFFF
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip_v291() {
        let original = ShowStoreOfferPacket::new("some-offer-id", true);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ShowStoreOfferPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.offer_id, "some-offer-id");
        assert!(decoded.shown_to_all);
    }

    #[test]
    fn test_roundtrip_v630() {
        let original = ShowStoreOfferPacket::with_redirect(
            "offer-123",
            StoreOfferRedirectType::DressingRoom,
        );

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 630).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ShowStoreOfferPacket::deserialize(&mut read_buf, 630).unwrap();

        assert_eq!(decoded.offer_id, "offer-123");
        assert_eq!(decoded.redirect_type, StoreOfferRedirectType::DressingRoom);
    }

    #[test]
    fn test_roundtrip_v859_uuid() {
        let uuid = "12345678-1234-5678-1234-567812345678";
        let original = ShowStoreOfferPacket::with_redirect(
            uuid,
            StoreOfferRedirectType::ThirdPartyServerPage,
        );

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 859).unwrap();

        assert_eq!(buf.len(), 17); // 16 bytes UUID + 1 byte redirect type

        let mut read_buf = buf.freeze();
        let decoded = ShowStoreOfferPacket::deserialize(&mut read_buf, 859).unwrap();

        assert_eq!(decoded.offer_id, uuid);
        assert_eq!(decoded.redirect_type, StoreOfferRedirectType::ThirdPartyServerPage);
    }

    #[test]
    fn test_redirect_type_values() {
        assert_eq!(StoreOfferRedirectType::Marketplace as u8, 0);
        assert_eq!(StoreOfferRedirectType::DressingRoom as u8, 1);
        assert_eq!(StoreOfferRedirectType::ThirdPartyServerPage as u8, 2);
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(ShowStoreOfferPacket::packet_id(), 91);
    }
}
