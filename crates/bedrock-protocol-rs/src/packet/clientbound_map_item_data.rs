//! Clientbound Map Item Data Packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ClientboundMapItemDataPacket.java
//! Serializer: org/cloudburstmc/protocol/bedrock/codec/v544/serializer/ClientboundMapItemDataSerializer_v544.java
//!
//! Sends map data to the client including texture updates, decorations, and tracked objects.

use bytes::{Buf, BufMut, Bytes, BytesMut};
use std::any::Any;

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

// Flags for packet content
const FLAG_TEXTURE_UPDATE: u32 = 0x02;
const FLAG_DECORATION_UPDATE: u32 = 0x04;
const FLAG_MAP_CREATION: u32 = 0x08;

/// Map decoration/icon on the map
#[derive(Debug, Clone, Default)]
pub struct MapDecoration {
    /// Icon image type
    pub image: u8,
    /// Rotation (0-15, where 0 is south)
    pub rotation: u8,
    /// X offset on map (-128 to 127)
    pub x_offset: i8,
    /// Y offset on map (-128 to 127)
    pub y_offset: i8,
    /// Optional label text
    pub label: String,
    /// ARGB color
    pub color: u32,
}

/// Type of tracked object on the map
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapTrackedObjectType {
    Entity = 0,
    Block = 1,
}

/// A tracked object on the map (entity or block)
#[derive(Debug, Clone)]
pub enum MapTrackedObject {
    /// A tracked entity
    Entity { entity_id: i64 },
    /// A tracked block position
    Block { x: i32, y: i32, z: i32 },
}

/// Map origin position (v544+)
#[derive(Debug, Clone, Copy, Default)]
pub struct MapOrigin {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

/// Clientbound Map Item Data Packet
///
/// Sends map content updates to the client.
#[derive(Debug, Clone, Default)]
pub struct ClientboundMapItemDataPacket {
    /// Unique map ID
    pub unique_map_id: i64,
    /// Dimension ID
    pub dimension_id: u8,
    /// Whether the map is locked (cannot be updated)
    pub locked: bool,
    /// Map origin in world coordinates (v544+)
    pub origin: MapOrigin,
    /// Scale level (0-4)
    pub scale: u8,
    /// Tracked entity IDs (for map creation)
    pub tracked_entity_ids: Vec<i64>,
    /// Tracked objects (entities and blocks)
    pub tracked_objects: Vec<MapTrackedObject>,
    /// Map decorations/icons
    pub decorations: Vec<MapDecoration>,
    /// Texture width
    pub width: i32,
    /// Texture height
    pub height: i32,
    /// X offset in texture
    pub x_offset: i32,
    /// Y offset in texture
    pub y_offset: i32,
    /// Pixel color data (ARGB format)
    pub colors: Vec<u32>,
}

impl ClientboundMapItemDataPacket {
    /// Create a new map packet with just an ID (for locked/empty maps)
    pub fn new(unique_map_id: i64) -> Self {
        Self {
            unique_map_id,
            ..Default::default()
        }
    }

    /// Check if this packet has texture data
    pub fn has_texture(&self) -> bool {
        !self.colors.is_empty()
    }

    /// Check if this packet has decoration data
    pub fn has_decorations(&self) -> bool {
        !self.decorations.is_empty() || !self.tracked_objects.is_empty()
    }

    /// Check if this packet has creation data
    pub fn has_creation_data(&self) -> bool {
        !self.tracked_entity_ids.is_empty()
    }

    /// Get the type flags for serialization
    fn get_type_flags(&self) -> u32 {
        let mut flags = 0u32;
        if self.has_texture() {
            flags |= FLAG_TEXTURE_UPDATE;
        }
        if self.has_decorations() {
            flags |= FLAG_DECORATION_UPDATE;
        }
        if self.has_creation_data() {
            flags |= FLAG_MAP_CREATION;
        }
        flags
    }
}

impl BedrockPacket for ClientboundMapItemDataPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::ClientboundMapItemData
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl VersionedPacket for ClientboundMapItemDataPacket {
    fn packet_id() -> u32 {
        0x43
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        if version >= 2168 {
            return self.serialize_v2168(buf, version);
        }

        // Write unique map ID
        buf.write_var_long(self.unique_map_id);

        // Calculate and write type flags
        let flags = self.get_type_flags();
        buf.write_unsigned_var_int(flags);

        // Write dimension and locked
        buf.put_u8(self.dimension_id);
        buf.put_u8(if self.locked { 1 } else { 0 });

        // Write origin (v544+)
        if version >= 544 {
            buf.write_var_int(self.origin.x);
            buf.write_var_int(self.origin.y);
            buf.write_var_int(self.origin.z);
        }

        // Map creation data
        if (flags & FLAG_MAP_CREATION) != 0 {
            buf.write_unsigned_var_int(self.tracked_entity_ids.len() as u32);
            for &entity_id in &self.tracked_entity_ids {
                buf.write_var_long(entity_id);
            }
        }

        // Scale (if any data type flag is set)
        if flags != 0 {
            buf.put_u8(self.scale);
        }

        // Decoration update
        if (flags & FLAG_DECORATION_UPDATE) != 0 {
            // Write tracked objects
            buf.write_unsigned_var_int(self.tracked_objects.len() as u32);
            for obj in &self.tracked_objects {
                match obj {
                    MapTrackedObject::Entity { entity_id } => {
                        buf.put_i32_le(MapTrackedObjectType::Entity as i32);
                        buf.write_var_long(*entity_id);
                    }
                    MapTrackedObject::Block { x, y, z } => {
                        buf.put_i32_le(MapTrackedObjectType::Block as i32);
                        buf.write_var_int(*x);
                        buf.write_block_y(*y, version);
                        buf.write_var_int(*z);
                    }
                }
            }

            // Write decorations
            buf.write_unsigned_var_int(self.decorations.len() as u32);
            for dec in &self.decorations {
                buf.put_u8(dec.image);
                buf.put_u8(dec.rotation);
                buf.put_i8(dec.x_offset);
                buf.put_i8(dec.y_offset);
                // Write label as length-prefixed string
                buf.write_string(&dec.label);
                buf.write_unsigned_var_int(dec.color);
            }
        }

        // Texture update
        if (flags & FLAG_TEXTURE_UPDATE) != 0 {
            buf.write_var_int(self.width);
            buf.write_var_int(self.height);
            buf.write_var_int(self.x_offset);
            buf.write_var_int(self.y_offset);

            buf.write_unsigned_var_int(self.colors.len() as u32);
            for &color in &self.colors {
                buf.write_unsigned_var_int(color);
            }
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        if version >= 2168 {
            return Self::deserialize_v2168(buf, version);
        }

        let unique_map_id = buf.read_var_long()?;
        let flags = buf.read_unsigned_var_int()?;
        let dimension_id = buf.read_u8()?;
        let locked = buf.read_bool()?;

        let origin = if version >= 544 {
            MapOrigin {
                x: buf.read_var_int()?,
                y: buf.read_var_int()?,
                z: buf.read_var_int()?,
            }
        } else {
            MapOrigin::default()
        };

        let mut packet = Self {
            unique_map_id,
            dimension_id,
            locked,
            origin,
            ..Default::default()
        };

        // Map creation data
        if (flags & FLAG_MAP_CREATION) != 0 {
            let count = buf.read_unsigned_var_int()? as usize;
            for _ in 0..count {
                packet.tracked_entity_ids.push(buf.read_var_long()?);
            }
        }

        // Scale
        if flags != 0 {
            packet.scale = buf.read_u8()?;
        }

        // Decoration update
        if (flags & FLAG_DECORATION_UPDATE) != 0 {
            // Read tracked objects
            let obj_count = buf.read_unsigned_var_int()? as usize;
            for _ in 0..obj_count {
                let obj_type = buf.get_i32_le();
                let obj = if obj_type == MapTrackedObjectType::Entity as i32 {
                    MapTrackedObject::Entity {
                        entity_id: buf.read_var_long()?,
                    }
                } else {
                    MapTrackedObject::Block {
                        x: buf.read_var_int()?,
                        y: buf.read_block_y(version)?,
                        z: buf.read_var_int()?,
                    }
                };
                packet.tracked_objects.push(obj);
            }

            // Read decorations
            let dec_count = buf.read_unsigned_var_int()? as usize;
            for _ in 0..dec_count {
                let image = buf.read_u8()?;
                let rotation = buf.read_u8()?;
                let x_offset = buf.read_i8()?;
                let y_offset = buf.read_i8()?;
                // Read label
                let label = buf.read_string()?;
                let color = buf.read_unsigned_var_int()?;

                packet.decorations.push(MapDecoration {
                    image,
                    rotation,
                    x_offset,
                    y_offset,
                    label,
                    color,
                });
            }
        }

        // Texture update
        if (flags & FLAG_TEXTURE_UPDATE) != 0 {
            packet.width = buf.read_var_int()?;
            packet.height = buf.read_var_int()?;
            packet.x_offset = buf.read_var_int()?;
            packet.y_offset = buf.read_var_int()?;

            let color_count = buf.read_unsigned_var_int()? as usize;
            for _ in 0..color_count {
                packet.colors.push(buf.read_unsigned_var_int()?);
            }
        }

        Ok(packet)
    }
}

impl ClientboundMapItemDataPacket {
    /// v2168 (`ClientboundMapItemDataSerializer_v2168`) replaces the single combined type-flags
    /// VarInt with one independent bool-prefixed optional per section (creation data, scale,
    /// tracked objects, decorations, and each texture field). This crate has no nullable
    /// counterpart for these fields, so - matching Geyser's own `JavaMapItemDataTranslator`,
    /// which always sets creation/scale/texture data together whenever it sends this packet at
    /// all, and only ever sets decorations/tracked objects together - presence is derived from
    /// non-emptiness, the same convention the pre-v2168 flag bits already used.
    fn serialize_v2168(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        buf.write_var_long(self.unique_map_id);
        buf.put_u8(self.dimension_id);
        buf.write_bool(self.locked);

        buf.write_var_int(self.origin.x);
        buf.write_var_int(self.origin.y);
        buf.write_var_int(self.origin.z);

        let has_creation_data = self.has_creation_data();
        buf.write_bool(has_creation_data);
        if has_creation_data {
            buf.write_unsigned_var_int(self.tracked_entity_ids.len() as u32);
            for &entity_id in &self.tracked_entity_ids {
                buf.write_var_long(entity_id);
            }
        }

        // Scale has no null representation in this crate; Geyser always provides one whenever
        // it sends this packet, so presence is unconditionally true.
        buf.write_bool(true);
        buf.put_u8(self.scale);

        let has_tracked_objects = !self.tracked_objects.is_empty();
        buf.write_bool(has_tracked_objects);
        if has_tracked_objects {
            buf.write_unsigned_var_int(self.tracked_objects.len() as u32);
            for obj in &self.tracked_objects {
                match obj {
                    MapTrackedObject::Entity { entity_id } => {
                        buf.put_i32_le(MapTrackedObjectType::Entity as i32);
                        buf.write_bool(true);
                        buf.write_var_long(*entity_id);
                        buf.write_bool(false);
                    }
                    MapTrackedObject::Block { x, y, z } => {
                        buf.put_i32_le(MapTrackedObjectType::Block as i32);
                        buf.write_bool(false);
                        buf.write_bool(true);
                        buf.write_var_int(*x);
                        buf.write_block_y(*y, version);
                        buf.write_var_int(*z);
                    }
                }
            }
        }

        let has_decorations = !self.decorations.is_empty();
        buf.write_bool(has_decorations);
        if has_decorations {
            buf.write_unsigned_var_int(self.decorations.len() as u32);
            for dec in &self.decorations {
                buf.put_u8(dec.image);
                buf.put_u8(dec.rotation);
                buf.put_i8(dec.x_offset);
                buf.put_i8(dec.y_offset);
                buf.write_string(&dec.label);
                // v2168 switches decoration color from an unsigned VarInt to a fixed LE i32.
                buf.put_i32_le(dec.color as i32);
            }
        }

        let has_texture = self.has_texture();
        buf.write_bool(has_texture);
        if has_texture {
            buf.write_var_int(self.width);
        }
        buf.write_bool(has_texture);
        if has_texture {
            buf.write_var_int(self.height);
        }
        buf.write_bool(has_texture);
        if has_texture {
            buf.write_var_int(self.x_offset);
        }
        buf.write_bool(has_texture);
        if has_texture {
            buf.write_var_int(self.y_offset);
        }

        buf.write_bool(has_texture);
        if has_texture {
            buf.write_unsigned_var_int(self.colors.len() as u32);
            // v2168 switches each color from an unsigned VarInt to a fixed LE i32.
            for &color in &self.colors {
                buf.put_i32_le(color as i32);
            }
        }

        Ok(())
    }

    fn deserialize_v2168(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let unique_map_id = buf.read_var_long()?;
        let dimension_id = buf.read_u8()?;
        let locked = buf.read_bool()?;

        let origin = MapOrigin {
            x: buf.read_var_int()?,
            y: buf.read_var_int()?,
            z: buf.read_var_int()?,
        };

        let mut packet = Self {
            unique_map_id,
            dimension_id,
            locked,
            origin,
            ..Default::default()
        };

        if buf.read_bool()? {
            let count = buf.read_unsigned_var_int()? as usize;
            for _ in 0..count {
                packet.tracked_entity_ids.push(buf.read_var_long()?);
            }
        }

        if buf.read_bool()? {
            packet.scale = buf.read_u8()?;
        }

        if buf.read_bool()? {
            let count = buf.read_unsigned_var_int()? as usize;
            for _ in 0..count {
                let _type_ordinal = buf.get_i32_le();

                // Java reads two independent, unconditional optionals here (not an else-if
                // chain): an entity-payload bool, then a block-payload bool. Exactly one is
                // ever `true` in practice, but both must always be consumed in order.
                let mut obj = None;
                if buf.read_bool()? {
                    obj = Some(MapTrackedObject::Entity {
                        entity_id: buf.read_var_long()?,
                    });
                }
                if buf.read_bool()? {
                    obj = Some(MapTrackedObject::Block {
                        x: buf.read_var_int()?,
                        y: buf.read_block_y(version)?,
                        z: buf.read_var_int()?,
                    });
                }
                let obj = obj.ok_or_else(|| {
                    ProtocolError::DeserializeError(
                        "ClientboundMapItemDataPacket tracked object had neither entity nor block payload".into(),
                    )
                })?;
                packet.tracked_objects.push(obj);
            }
        }

        if buf.read_bool()? {
            let count = buf.read_unsigned_var_int()? as usize;
            for _ in 0..count {
                let image = buf.read_u8()?;
                let rotation = buf.read_u8()?;
                let x_offset = buf.read_i8()?;
                let y_offset = buf.read_i8()?;
                let label = buf.read_string()?;
                let color = buf.get_i32_le() as u32;

                packet.decorations.push(MapDecoration {
                    image,
                    rotation,
                    x_offset,
                    y_offset,
                    label,
                    color,
                });
            }
        }

        if buf.read_bool()? {
            packet.width = buf.read_var_int()?;
        }
        if buf.read_bool()? {
            packet.height = buf.read_var_int()?;
        }
        if buf.read_bool()? {
            packet.x_offset = buf.read_var_int()?;
        }
        if buf.read_bool()? {
            packet.y_offset = buf.read_var_int()?;
        }

        if buf.read_bool()? {
            let color_count = buf.read_unsigned_var_int()? as usize;
            if buf.remaining() < color_count * 4 {
                return Err(ProtocolError::BufferUnderflow);
            }
            for _ in 0..color_count {
                packet.colors.push(buf.get_i32_le() as u32);
            }
        }

        Ok(packet)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_empty_map() {
        let packet = ClientboundMapItemDataPacket::new(12345);
        assert_eq!(packet.unique_map_id, 12345);
        assert!(!packet.has_texture());
        assert!(!packet.has_decorations());
        assert!(!packet.has_creation_data());
    }

    #[test]
    fn test_map_with_texture() {
        let mut packet = ClientboundMapItemDataPacket::new(1);
        packet.width = 128;
        packet.height = 128;
        packet.colors = vec![0xFFFFFFFF; 128 * 128]; // White map

        assert!(packet.has_texture());
        assert_eq!(packet.get_type_flags() & FLAG_TEXTURE_UPDATE, FLAG_TEXTURE_UPDATE);
    }

    #[test]
    fn test_map_decoration() {
        let dec = MapDecoration {
            image: 0, // White arrow
            rotation: 8,
            x_offset: 0,
            y_offset: 0,
            label: "Player".to_string(),
            color: 0xFFFFFFFF,
        };

        assert_eq!(dec.image, 0);
        assert_eq!(dec.rotation, 8);
    }

    #[test]
    fn test_serialize_deserialize() {
        let mut packet = ClientboundMapItemDataPacket::new(42);
        packet.dimension_id = 0;
        packet.locked = true;
        packet.scale = 2;
        packet.width = 64;
        packet.height = 64;
        packet.colors = vec![0xFF00FF00; 64 * 64]; // Green map

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 544).unwrap();

        let mut bytes = buf.freeze();
        let decoded = ClientboundMapItemDataPacket::deserialize(&mut bytes, 544).unwrap();

        assert_eq!(decoded.unique_map_id, 42);
        assert_eq!(decoded.dimension_id, 0);
        assert!(decoded.locked);
        assert_eq!(decoded.scale, 2);
        assert_eq!(decoded.width, 64);
        assert_eq!(decoded.height, 64);
        assert_eq!(decoded.colors.len(), 64 * 64);
    }

    #[test]
    fn test_roundtrip_v2168_full_packet() {
        let mut packet = ClientboundMapItemDataPacket::new(-7);
        packet.dimension_id = 1;
        packet.locked = true;
        packet.origin = MapOrigin { x: 10, y: -20, z: 30 };
        packet.tracked_entity_ids = vec![-7];
        packet.scale = 3;
        packet.tracked_objects = vec![
            MapTrackedObject::Entity { entity_id: 99 },
            MapTrackedObject::Block { x: 5, y: 64, z: -5 },
        ];
        packet.decorations = vec![MapDecoration {
            image: 4,
            rotation: 8,
            x_offset: -1,
            y_offset: 1,
            label: "icon".to_string(),
            color: 0xFF00FF00,
        }];
        packet.width = 16;
        packet.height = 16;
        packet.x_offset = 2;
        packet.y_offset = -2;
        packet.colors = vec![0xFF112233, 0x00445566];

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 2168).unwrap();

        let mut bytes = buf.freeze();
        let decoded = ClientboundMapItemDataPacket::deserialize(&mut bytes, 2168).unwrap();
        assert!(bytes.is_empty());

        assert_eq!(decoded.unique_map_id, -7);
        assert_eq!(decoded.dimension_id, 1);
        assert!(decoded.locked);
        assert_eq!(decoded.origin.x, 10);
        assert_eq!(decoded.origin.y, -20);
        assert_eq!(decoded.origin.z, 30);
        assert_eq!(decoded.tracked_entity_ids, vec![-7]);
        assert_eq!(decoded.scale, 3);
        assert_eq!(decoded.tracked_objects.len(), 2);
        match decoded.tracked_objects[0] {
            MapTrackedObject::Entity { entity_id } => assert_eq!(entity_id, 99),
            _ => panic!("expected entity"),
        }
        match decoded.tracked_objects[1] {
            MapTrackedObject::Block { x, y, z } => {
                assert_eq!((x, y, z), (5, 64, -5));
            }
            _ => panic!("expected block"),
        }
        assert_eq!(decoded.decorations.len(), 1);
        assert_eq!(decoded.decorations[0].label, "icon");
        assert_eq!(decoded.decorations[0].color, 0xFF00FF00);
        assert_eq!(decoded.width, 16);
        assert_eq!(decoded.height, 16);
        assert_eq!(decoded.x_offset, 2);
        assert_eq!(decoded.y_offset, -2);
        assert_eq!(decoded.colors, vec![0xFF112233, 0x00445566]);
    }

    #[test]
    fn test_roundtrip_v2168_empty_map_all_absent() {
        let packet = ClientboundMapItemDataPacket::new(1);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 2168).unwrap();

        let mut bytes = buf.freeze();
        let decoded = ClientboundMapItemDataPacket::deserialize(&mut bytes, 2168).unwrap();
        assert!(bytes.is_empty());

        assert!(decoded.tracked_entity_ids.is_empty());
        assert!(decoded.tracked_objects.is_empty());
        assert!(decoded.decorations.is_empty());
        assert!(decoded.colors.is_empty());
        // Scale is unconditionally present at v2168 in this crate's model.
        assert_eq!(decoded.scale, 0);
    }
}
