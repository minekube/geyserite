//! The picture and the icons of a map
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ClientboundMapItemDataPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ClientboundMapItemDataPacket.java

use bytes::{Bytes, BytesMut};

use super::VersionedPacket;
use crate::types::{ProtocolError, ProtocolResult, VarIntRead, VarIntWrite};
use crate::wire::{
    prelude::*, read_entries, read_list, write_list, BlockPos, Codec, I32Le, List, Opt, U32Le, VarLong, VarUint,
};

const FLAG_TEXTURE_UPDATE: u32 = 2;
const FLAG_DECORATION_UPDATE: u32 = 4;
const FLAG_MAP_CREATION: u32 = 8;

/// An icon
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MapDecoration {
    pub image: u8,
    pub rotation: u8,
    pub x_offset: i8,
    pub y_offset: i8,
    pub label: String,
    pub color: u32,
}

impl Wire for MapDecoration {
    fn write(&self, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        self.image.write(buf, version)?;
        self.rotation.write(buf, version)?;
        self.x_offset.write(buf, version)?;
        self.y_offset.write(buf, version)?;
        self.label.write(buf, version)?;
        Color::write(&self.color, buf, version)
    }

    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<Self> {
        Ok(Self {
            image: Wire::read(buf, version)?,
            rotation: Wire::read(buf, version)?,
            x_offset: Wire::read(buf, version)?,
            y_offset: Wire::read(buf, version)?,
            label: Wire::read(buf, version)?,
            color: Color::read(buf, version)?,
        })
    }
}

/// What an icon belongs to
#[derive(Debug, Clone, PartialEq)]
pub enum MapTrackedObject {
    Entity { entity_id: i64 },
    Block { position: Vector3i },
}

impl Wire for MapTrackedObject {
    fn write(&self, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        // Both are optional since 2168
        let present = |buf: &mut BytesMut, present: bool| {
            if version >= 2168 {
                buf.write_bool(present);
            }
        };
        match self {
            Self::Entity { entity_id } => {
                I32Le::write(&0i32, buf, version)?;
                present(buf, true);
                buf.write_var_long(*entity_id);
                present(buf, false);
            }
            Self::Block { position } => {
                I32Le::write(&1i32, buf, version)?;
                present(buf, false);
                present(buf, true);
                BlockPos::write(position, buf, version)?;
            }
        }
        Ok(())
    }

    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<Self> {
        let id: i32 = I32Le::read(buf, version)?;
        if !(0..=1).contains(&id) {
            return Err(ProtocolError::InvalidEnumValue(id));
        }
        let (is_entity, is_block) = (id == 0, id == 1);
        let present = |buf: &mut Bytes, expected: bool| {
            if version >= 2168 && buf.read_bool()? != expected {
                return Err(ProtocolError::DeserializeError(format!("the value does not fit the type {id}")));
            }
            Ok(expected)
        };
        let mut object = None;
        if present(buf, is_entity)? {
            object = Some(Self::Entity { entity_id: buf.read_var_long()? });
        }
        if present(buf, is_block)? {
            object = Some(Self::Block { position: BlockPos::read(buf, version)? });
        }
        object.ok_or(ProtocolError::InvalidEnumValue(id))
    }
}

/// ABGR
struct Color;
impl Codec<u32> for Color {
    fn write(color: &u32, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        if version >= 2168 {
            U32Le::write(color, buf, version)
        } else {
            VarUint::write(color, buf, version)
        }
    }
    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<u32> {
        if version >= 2168 {
            U32Le::read(buf, version)
        } else {
            VarUint::read(buf, version)
        }
    }
}

/// The colors of a part of the map. A whole map has more of them than a list may have entries.
struct Colors;
impl Codec<Vec<u32>> for Colors {
    fn write(colors: &Vec<u32>, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        write_list(buf, colors, |buf, color| Color::write(color, buf, version))
    }
    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<Vec<u32>> {
        let len = buf.read_unsigned_var_int()? as usize;
        read_entries(buf, len, |buf| Color::read(buf, version))
    }
}

/// What is `None` does not change. Before 2168 an empty list is the same as `None`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ClientboundMapItemDataPacket {
    pub unique_map_id: i64,
    pub dimension_id: u8,
    pub locked: bool,
    pub origin: Vector3i,
    pub tracked_entity_ids: Option<Vec<i64>>,
    pub scale: Option<u8>,
    pub tracked_objects: Option<Vec<MapTrackedObject>>,
    pub decorations: Option<Vec<MapDecoration>>,
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub x_offset: Option<i32>,
    pub y_offset: Option<i32>,
    pub colors: Option<Vec<u32>>,
}

type Ids = List<VarLong>;

impl VersionedPacket for ClientboundMapItemDataPacket {
    fn packet_id() -> u32 {
        67
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        fn some<T>(list: &Option<Vec<T>>) -> bool {
            list.as_ref().is_some_and(|list| !list.is_empty())
        }
        buf.write_var_long(self.unique_map_id);
        let mut flags = 0;
        if version < 2168 {
            for (flag, set) in [
                (FLAG_TEXTURE_UPDATE, some(&self.colors)),
                (FLAG_DECORATION_UPDATE, some(&self.decorations) || some(&self.tracked_objects)),
                (FLAG_MAP_CREATION, some(&self.tracked_entity_ids)),
            ] {
                flags |= if set { flag } else { 0 };
            }
            buf.write_unsigned_var_int(flags);
        }
        self.dimension_id.write(buf, version)?;
        self.locked.write(buf, version)?;
        self.origin.write(buf, version)?;

        if version >= 2168 {
            Opt::<Ids>::write(&self.tracked_entity_ids, buf, version)?;
            self.scale.write(buf, version)?;
            self.tracked_objects.write(buf, version)?;
            self.decorations.write(buf, version)?;
            for number in [&self.width, &self.height, &self.x_offset, &self.y_offset] {
                number.write(buf, version)?;
            }
            return Opt::<Colors>::write(&self.colors, buf, version);
        }
        if let Some(ids) = self.tracked_entity_ids.as_ref().filter(|_| flags & FLAG_MAP_CREATION != 0) {
            Ids::write(ids, buf, version)?;
        }
        if flags != 0 {
            self.scale.unwrap_or(0).write(buf, version)?;
        }
        if flags & FLAG_DECORATION_UPDATE != 0 {
            write_list(buf, self.tracked_objects.as_deref().unwrap_or(&[]), |buf, object| object.write(buf, version))?;
            write_list(buf, self.decorations.as_deref().unwrap_or(&[]), |buf, decoration| {
                decoration.write(buf, version)
            })?;
        }
        if let Some(colors) = self.colors.as_ref().filter(|_| flags & FLAG_TEXTURE_UPDATE != 0) {
            for number in [self.width, self.height, self.x_offset, self.y_offset] {
                let missing = || ProtocolError::SerializeError("the colors of a map need a size and an offset".into());
                buf.write_var_int(number.ok_or_else(missing)?);
            }
            Colors::write(colors, buf, version)?;
        }
        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> ProtocolResult<Self> {
        let mut packet = Self { unique_map_id: buf.read_var_long()?, ..Default::default() };
        let flags = if version < 2168 { buf.read_unsigned_var_int()? } else { 0 };
        packet.dimension_id = Wire::read(buf, version)?;
        packet.locked = Wire::read(buf, version)?;
        packet.origin = Wire::read(buf, version)?;

        if version >= 2168 {
            packet.tracked_entity_ids = Opt::<Ids>::read(buf, version)?;
            packet.scale = Wire::read(buf, version)?;
            packet.tracked_objects = Wire::read(buf, version)?;
            packet.decorations = Wire::read(buf, version)?;
            packet.width = Wire::read(buf, version)?;
            packet.height = Wire::read(buf, version)?;
            packet.x_offset = Wire::read(buf, version)?;
            packet.y_offset = Wire::read(buf, version)?;
            packet.colors = Opt::<Colors>::read(buf, version)?;
            return Ok(packet);
        }
        if flags & FLAG_MAP_CREATION != 0 {
            packet.tracked_entity_ids = Some(Ids::read(buf, version)?);
        }
        if flags & (FLAG_MAP_CREATION | FLAG_DECORATION_UPDATE | FLAG_TEXTURE_UPDATE) != 0 {
            packet.scale = Some(Wire::read(buf, version)?);
        }
        if flags & FLAG_DECORATION_UPDATE != 0 {
            packet.tracked_objects = Some(read_list(buf, |buf| Wire::read(buf, version))?);
            packet.decorations = Some(read_list(buf, |buf| Wire::read(buf, version))?);
        }
        if flags & FLAG_TEXTURE_UPDATE != 0 {
            packet.width = Some(buf.read_var_int()?);
            packet.height = Some(buf.read_var_int()?);
            packet.x_offset = Some(buf.read_var_int()?);
            packet.y_offset = Some(buf.read_var_int()?);
            packet.colors = Some(Colors::read(buf, version)?);
        }
        Ok(packet)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(packet: &ClientboundMapItemDataPacket, version: i32) -> Vec<u8> {
        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, version).unwrap();
        assert_eq!(&ClientboundMapItemDataPacket::deserialize(&mut buf.clone().freeze(), version).unwrap(), packet);
        buf.to_vec()
    }

    fn icons() -> ClientboundMapItemDataPacket {
        ClientboundMapItemDataPacket {
            unique_map_id: 3,
            tracked_entity_ids: Some(vec![3]),
            scale: Some(1),
            tracked_objects: Some(vec![MapTrackedObject::Entity { entity_id: 1 }]),
            decorations: Some(vec![MapDecoration {
                image: 4,
                rotation: 8,
                x_offset: -1,
                y_offset: 2,
                label: "a".into(),
                color: 0xff,
            }]),
            ..Default::default()
        }
    }

    #[test]
    fn a_map_with_icons() {
        assert_eq!(
            bytes(&icons(), 1001),
            [6, 12, 0, 0, 0, 0, 0, 1, 6, 1, 1, 0, 0, 0, 0, 2, 1, 4, 8, 0xff, 2, 1, b'a', 0xff, 1]
        );
        assert_eq!(
            bytes(&icons(), 2169),
            [
                &[6, 0, 0, 0, 0, 0, 1, 1, 6, 1, 1][..],
                &[1, 1, 0, 0, 0, 0, 1, 2, 0],
                &[1, 1, 4, 8, 0xff, 2, 1, b'a', 0xff, 0, 0, 0],
                &[0, 0, 0, 0, 0],
            ]
            .concat()
        );
    }

    #[test]
    fn a_map_with_a_picture() {
        let packet = ClientboundMapItemDataPacket {
            scale: Some(0),
            width: Some(2),
            height: Some(1),
            x_offset: Some(5),
            y_offset: Some(0),
            colors: Some(vec![1, 0xff00_0000]),
            ..Default::default()
        };
        assert_eq!(bytes(&packet, 1001), [0, 2, 0, 0, 0, 0, 0, 0, 4, 2, 10, 0, 2, 1, 0x80, 0x80, 0x80, 0xf8, 0xf]);
        assert_eq!(
            bytes(&packet, 2169),
            [0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 1, 4, 1, 2, 1, 10, 1, 0, 1, 2, 1, 0, 0, 0, 0, 0, 0, 0xff]
        );
    }

    #[test]
    fn a_whole_map_has_more_colors_than_a_list_has_entries() {
        let packet = ClientboundMapItemDataPacket {
            scale: Some(0),
            width: Some(128),
            height: Some(128),
            x_offset: Some(0),
            y_offset: Some(0),
            colors: Some(vec![7; 128 * 128]),
            ..Default::default()
        };
        bytes(&packet, 1001);
        bytes(&packet, 2169);
    }

    #[test]
    fn a_block_has_a_position() {
        let object = MapTrackedObject::Block { position: Vector3i::new(1, -2, 3) };
        for version in [924, 2169] {
            let mut buf = BytesMut::new();
            object.write(&mut buf, version).unwrap();
            assert_eq!(MapTrackedObject::read(&mut buf.freeze(), version).unwrap(), object);
        }
        // An entity without an id
        assert!(MapTrackedObject::read(&mut Bytes::from_static(&[0, 0, 0, 0, 0, 0]), 2169).is_err());
    }
}
