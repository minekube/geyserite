//! Player list packet
//!
//! Adds players to the player list, or removes them. The client takes the skin of a player from it.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/PlayerListPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/PlayerListPacket.java

use std::ops::Range;

use bytes::{BufMut, Bytes, BytesMut};
use uuid::Uuid;

use crate::packet::VersionedPacket;
use crate::types::{ProtocolError, ProtocolResult, SerializedSkin, VarIntRead, VarIntWrite};
use crate::wire::{limits, read_entries, read_len, write_list, Wire};

/// Since 2168 every entry has its own action on the wire. Geyser always gives all entries of a
/// packet the same one, so a packet with both can not be made here and is an error when read.
#[derive(Debug, Clone, PartialEq)]
pub enum PlayerListAction {
    Add(Vec<PlayerListEntry>),
    Remove(Vec<Uuid>),
}

impl Default for PlayerListAction {
    fn default() -> Self {
        PlayerListAction::Remove(Vec::new())
    }
}

/// `BuildPlatform.UNKNOWN`. The client gives up on an entry with a platform it does not know,
/// 0 included.
pub const BUILD_PLATFORM_UNKNOWN: i32 = -1;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlayerListEntry {
    pub uuid: Uuid,
    /// The unique entity id
    pub entity_id: i64,
    pub name: String,
    pub xuid: String,
    pub platform_chat_id: String,
    /// [`BUILD_PLATFORM_UNKNOWN`] if not known
    pub build_platform: i32,
    pub skin: SerializedSkin,
    pub teacher: bool,
    pub host: bool,
    pub sub_client: bool,
    /// ARGB, of the player on the locator bar
    pub color: u32,
    /// On the wire before 2168 only. From then on it is part of the skin.
    pub trusted_skin: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlayerListPacket {
    pub action: PlayerListAction,
}

impl PlayerListPacket {
    pub const PACKET_ID: u32 = 63;

    pub fn add(entries: Vec<PlayerListEntry>) -> Self {
        Self { action: PlayerListAction::Add(entries) }
    }

    pub fn remove(uuids: Vec<Uuid>) -> Self {
        Self { action: PlayerListAction::Remove(uuids) }
    }
}

/// Writes the body of a packet that adds these entries, which only have to exist one at a time.
/// They hold the pixels of a skin, so many of them need a lot of memory.
pub fn write_added_entries<E: std::borrow::Borrow<PlayerListEntry>>(
    entries: impl ExactSizeIterator<Item = E>,
    buf: &mut BytesMut,
    version: i32,
    skins: &mut Vec<Range<usize>>,
) -> ProtocolResult<()> {
    if version >= 2168 {
        buf.write_unsigned_var_int(entries.len() as u32);
        for entry in entries {
            buf.write_unsigned_var_int(1);
            buf.put_u8(ADD);
            skins.push(entry.borrow().write_with_skin(buf, version)?);
        }
        return Ok(());
    }
    buf.put_u8(ADD);
    buf.write_unsigned_var_int(entries.len() as u32);
    let mut trusted = Vec::with_capacity(entries.len());
    for entry in entries {
        skins.push(entry.borrow().write_with_skin(buf, version)?);
        trusted.push(entry.borrow().trusted_skin);
    }
    trusted.into_iter().for_each(|trusted| buf.write_bool(trusted));
    Ok(())
}

const ADD: u8 = 0;
const REMOVE: u8 = 1;

impl VersionedPacket for PlayerListPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        match &self.action {
            PlayerListAction::Add(entries) => write_added_entries(entries.iter(), buf, version, &mut Vec::new()),
            PlayerListAction::Remove(uuids) if version >= 2168 => write_list(buf, uuids, |buf, uuid| {
                buf.write_unsigned_var_int(0);
                buf.put_u8(REMOVE);
                uuid.write(buf, version)
            }),
            PlayerListAction::Remove(uuids) => {
                buf.put_u8(REMOVE);
                uuids.write(buf, version)
            }
        }
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> ProtocolResult<Self> {
        if version >= 2168 {
            let (mut added, mut removed) = (Vec::new(), Vec::new());
            for _ in 0..read_len(buf, limits::LIST)? {
                let add = buf.read_unsigned_var_int()? == 1;
                u8::read(buf, version)?;
                if add {
                    added.push(PlayerListEntry::read(buf, version)?);
                } else {
                    removed.push(Uuid::read(buf, version)?);
                }
            }
            return match (added.is_empty(), removed.is_empty()) {
                (false, false) => Err(ProtocolError::DeserializeError("a player list that adds and removes".into())),
                (false, true) => Ok(Self::add(added)),
                _ => Ok(Self::remove(removed)),
            };
        }
        match u8::read(buf, version)? {
            ADD => {
                let len = read_len(buf, limits::LIST)?;
                let mut entries = read_entries(buf, len, |buf| PlayerListEntry::read(buf, version))?;
                for entry in &mut entries {
                    entry.trusted_skin = buf.read_bool()?;
                }
                Ok(Self::add(entries))
            }
            REMOVE => Ok(Self::remove(Vec::read(buf, version)?)),
            action => Err(ProtocolError::InvalidEnumValue(action as i32)),
        }
    }
}

impl PlayerListEntry {
    /// Returns where the skin is in the buffer. All clients of a version get the same bytes for the same skin.
    fn write_with_skin(&self, buf: &mut BytesMut, version: i32) -> ProtocolResult<Range<usize>> {
        self.uuid.write(buf, version)?;
        buf.write_var_long(self.entity_id);
        buf.write_string(&self.name);
        buf.write_string(&self.xuid);
        if version >= 2225 {
            buf.write_string(&self.skin.play_fab_id);
        }
        buf.write_string(&self.platform_chat_id);
        buf.put_i32_le(self.build_platform);
        let start = buf.len();
        self.skin.write(buf, version)?;
        let skin = start..buf.len();
        buf.write_bool(self.teacher);
        buf.write_bool(self.host);
        buf.write_bool(self.sub_client);
        buf.put_u32_le(self.color);
        Ok(skin)
    }
}

impl Wire for PlayerListEntry {
    fn write(&self, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        self.write_with_skin(buf, version).map(drop)
    }

    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<Self> {
        let uuid = Uuid::read(buf, version)?;
        let entity_id = buf.read_var_long()?;
        let name = buf.read_string()?;
        let xuid = buf.read_string()?;
        let play_fab_id = if version >= 2225 { Some(buf.read_string()?) } else { None };
        let platform_chat_id = buf.read_string()?;
        let build_platform = u32::read(buf, version)? as i32;
        let mut skin = SerializedSkin::read(buf, version)?;
        if let Some(id) = play_fab_id {
            skin.play_fab_id = id;
        }
        Ok(Self {
            uuid,
            entity_id,
            name,
            xuid,
            platform_chat_id,
            build_platform,
            teacher: buf.read_bool()?,
            host: buf.read_bool()?,
            sub_client: buf.read_bool()?,
            color: u32::read(buf, version)?,
            trusted_skin: version >= 2168 && skin.trusted,
            skin,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(packet: &PlayerListPacket, version: i32) -> Vec<u8> {
        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, version).unwrap();
        assert_eq!(&PlayerListPacket::deserialize(&mut buf.clone().freeze(), version).unwrap(), packet);
        buf.to_vec()
    }

    fn steve() -> PlayerListPacket {
        PlayerListPacket::add(vec![PlayerListEntry {
            uuid: Uuid::from_u64_pair(1, 2),
            entity_id: 42,
            name: "Steve".into(),
            xuid: "x".into(),
            platform_chat_id: "c".into(),
            build_platform: BUILD_PLATFORM_UNKNOWN,
            skin: SerializedSkin {
                play_fab_id: "fab".into(),
                arm_size: "wide".into(),
                skin_color: "#0".into(),
                trusted: true,
                ..Default::default()
            },
            host: true,
            color: 0xffaabbcc,
            trusted_skin: true,
            ..Default::default()
        }])
    }

    const UUID: [u8; 16] = [1, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0];

    #[test]
    fn every_entry_has_its_action_since_2168() {
        let start = [&[1, 1, 0], &UUID[..], b"\x54\x05Steve\x01x\x01c\xff\xff\xff\xff\0\x03fab"].concat();
        assert!(bytes(&steve(), 2169).starts_with(&start));
        assert!(bytes(&steve(), 2169).ends_with(b"\x04true\0\0\x01\0\xcc\xbb\xaa\xff"));

        let remove = PlayerListPacket::remove(vec![Uuid::from_u64_pair(1, 2)]);
        assert_eq!(bytes(&remove, 2169), [&[1, 0, 1], &UUID[..]].concat());
        assert_eq!(bytes(&remove, 1001), [&[1, 1], &UUID[..]].concat());
    }

    #[test]
    fn the_play_fab_id_is_part_of_the_entry_since_2225() {
        let start = [&[1, 1, 0], &UUID[..], b"\x54\x05Steve\x01x\x03fab\x01c\xff\xff\xff\xff\0\0"].concat();
        assert!(bytes(&steve(), 2225).starts_with(&start));
    }

    #[test]
    fn older_versions_end_with_the_trusted_skins() {
        let mut packet = steve();
        let PlayerListAction::Add(entries) = &mut packet.action else { panic!() };
        entries[0].skin.trusted = false; // not on the wire
        let bytes = bytes(&packet, 1001);
        assert!(bytes.starts_with(&[&[0, 1], &UUID[..]].concat()));
        assert!(bytes.ends_with(b"\0\x01\0\xcc\xbb\xaa\xff\x01"));
    }
}
