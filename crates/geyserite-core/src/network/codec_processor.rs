//! Which packets a client may send, and which of them nobody has to read
//!
//! Ported from: org/geysermc/geyser/network/bedrock/CodecProcessor.java
//! Ported from: org/geysermc/geyser/network/bedrock/IllegalPacketException.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/network/bedrock/CodecProcessor.java

use bedrock_protocol_rs::codec::{codec, PacketRecipient};
use bedrock_protocol_rs::types::{ProtocolError, ProtocolResult, VarIntRead};
use bytes::{Buf, Bytes};

use super::protocol::DEFAULT_BEDROCK_PROTOCOL;

/// Packets that are unused, deprecated or for education, and movements, which come with the input
const ILLEGAL: [u32; 15] = [
    18,  // MoveEntityAbsolute
    19,  // MovePlayer
    53,  // CraftingEvent
    94,  // SubClientLogin
    98,  // NpcRequest
    109, // LabTable
    135, // ClientCacheBlobStatus
    155, // DebugInfo
    171, // CreatePhoto
    173, // PhotoInfoRequest
    175, // SubChunkRequest
    177, // ScriptMessage
    178, // CodeBuilderSource
    190, // EditorNetwork
    194, // GameTestRequest
];

/// Packets that nobody needs. They aren't read, so they can't be broken, either.
///
/// Extensions get them before this, so partnered servers don't have to turn on the ones they use, as
/// they do in Java with `Geyser.PartneredServerPackets`.
const IGNORED: [u32; 21] = [
    4,   // ClientToServerHandshake
    32,  // MobArmorEquipment
    37,  // EntityFall
    39,  // SetEntityData
    40,  // SetEntityMotion
    41,  // SetEntityLink
    48,  // PlayerHotbar
    64,  // SimpleEvent
    68,  // MapInfoRequest
    74,  // BossEvent
    92,  // PurchaseReceipt
    93,  // PlayerSkin
    129, // ClientCacheStatus
    131, // MapCreateLockedCopy
    139, // MultiplayerSettings
    140, // SettingsCommand
    141, // AnvilDamage
    152, // EmoteList
    305, // RefreshEntitlements
    342, // PartyChanged
    356, // ServerboundMatchmakingCancel
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClientPacket {
    Readable,
    Ignored,
    Illegal,
    /// Only a server sends it
    WrongDirection,
}

pub fn check(id: u32, version: i32) -> ClientPacket {
    let codec = codec(version).or_else(|| codec(DEFAULT_BEDROCK_PROTOCOL));
    match codec.and_then(|codec| codec.definition(id)) {
        Some(definition) if definition.recipient == PacketRecipient::Client => ClientPacket::WrongDirection,
        _ if ILLEGAL.contains(&id) => ClientPacket::Illegal,
        Some(_) if !IGNORED.contains(&id) => ClientPacket::Readable,
        _ => ClientPacket::Ignored,
    }
}

/// The slot of the hotbar that the player holds now, and the container it is in.
///
/// Items can have a lot of data that nobody needs here, so it's skipped.
pub fn read_held_slot(buf: &mut Bytes, version: i32) -> ProtocolResult<(u8, i8)> {
    buf.read_unsigned_var_long()?;
    if version < 975 {
        skip_item(buf)?;
    } else {
        skip_item_descriptor(buf, version)?;
    }
    let [_inventory_slot, hotbar_slot, container_id] = *take(buf, 3)? else {
        return Err(ProtocolError::BufferUnderflow);
    };
    Ok((hotbar_slot, container_id as i8))
}

fn skip_item(buf: &mut Bytes) -> ProtocolResult<()> {
    if buf.read_var_int()? == 0 {
        return Ok(());
    }
    take(buf, 2)?;
    buf.read_unsigned_var_int()?;
    if take(buf, 1)?[0] != 0 {
        buf.read_var_int()?;
    }
    buf.read_var_int()?;
    skip_user_data(buf)
}

fn skip_item_descriptor(buf: &mut Bytes, version: i32) -> ProtocolResult<()> {
    take(buf, 4)?;
    buf.read_unsigned_var_int()?;
    if take(buf, 1)?[0] != 0 {
        if version < 2168 {
            let kind = buf.read_unsigned_var_int()?;
            if kind > 2 {
                return Err(ProtocolError::InvalidEnumValue(kind as i32));
            }
        }
        buf.read_var_int()?;
    }
    buf.read_unsigned_var_int()?;
    skip_user_data(buf)
}

fn skip_user_data(buf: &mut Bytes) -> ProtocolResult<()> {
    let len = buf.read_unsigned_var_int()?;
    take(buf, len as usize)?;
    Ok(())
}

fn take(buf: &mut Bytes, len: usize) -> ProtocolResult<Bytes> {
    if buf.remaining() < len {
        return Err(ProtocolError::BufferUnderflow);
    }
    Ok(buf.split_to(len))
}

#[cfg(test)]
mod tests {
    use bedrock_protocol_rs::packet::{MobEquipmentPacket, VersionedPacket};
    use bedrock_protocol_rs::types::ItemData;
    use bytes::BytesMut;

    use super::*;
    use crate::network::protocol::SUPPORTED_PROTOCOLS;

    fn versions() -> impl Iterator<Item = i32> {
        SUPPORTED_PROTOCOLS.iter().map(|supported| supported.protocol)
    }

    #[test]
    fn a_client_may_not_send_every_packet() {
        let packets = [
            (1, ClientPacket::Readable),        // Login
            (11, ClientPacket::WrongDirection), // StartGame
            (19, ClientPacket::Illegal),        // MovePlayer
            (49, ClientPacket::WrongDirection), // InventoryContent
            (93, ClientPacket::Ignored),        // PlayerSkin
            (144, ClientPacket::Readable),      // PlayerAuthInput
            (356, ClientPacket::Ignored),       // ServerboundMatchmakingCancel
            (9999, ClientPacket::Ignored),      // Nobody knows it
        ];
        for version in versions().chain([0]) {
            for (id, expected) in packets {
                assert_eq!(check(id, version), expected, "{id} of {version}");
            }
        }
    }

    #[test]
    fn the_item_before_the_slot_is_skipped() {
        let item = ItemData {
            runtime_id: 5,
            count: 64,
            damage: 300,
            using_net_id: true,
            net_id: 77,
            block_runtime_id: 1234,
            ..ItemData::AIR
        };
        for version in versions() {
            for item in [&item, &ItemData::AIR] {
                let packet = MobEquipmentPacket::new(300, item.clone())
                    .with_inventory_slot(7)
                    .with_hotbar_slot(3)
                    .with_container_id(119);
                let mut buf = BytesMut::new();
                packet.serialize(&mut buf, version).unwrap();
                let bytes = buf.freeze();
                let mut rest = bytes.clone();
                assert_eq!(read_held_slot(&mut rest, version).unwrap(), (3, 119), "{version}");
                assert!(rest.is_empty(), "{version}");
                assert!(read_held_slot(&mut bytes.slice(..bytes.len() - 1), version).is_err());
            }
        }
    }
}
