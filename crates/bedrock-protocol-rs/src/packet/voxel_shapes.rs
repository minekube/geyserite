//! Voxel shapes packet
//!
//! Tells the client about collision shapes that blocks can use by their name.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/VoxelShapesPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/VoxelShapesPacket.java
//!
//! Packet ID: 337 (since v924)

use bytes::{Bytes, BytesMut};

use super::VersionedPacket;
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct VoxelShape {
    pub size: [u8; 3],
    pub cells: Vec<u8>,
    pub x_coordinates: Vec<f32>,
    pub y_coordinates: Vec<f32>,
    pub z_coordinates: Vec<f32>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct VoxelShapesPacket {
    pub shapes: Vec<VoxelShape>,
    /// The names of the shapes with their index
    pub names: Vec<(String, u16)>,
    /// Since v944
    pub custom_shape_count: u16,
}

impl VersionedPacket for VoxelShapesPacket {
    fn packet_id() -> u32 {
        337
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        buf.write_unsigned_var_int(self.shapes.len() as u32);
        for shape in &self.shapes {
            buf.extend_from_slice(&shape.size);
            buf.write_byte_array(&shape.cells);
            for coordinates in [&shape.x_coordinates, &shape.y_coordinates, &shape.z_coordinates] {
                buf.write_unsigned_var_int(coordinates.len() as u32);
                coordinates.iter().for_each(|coordinate| buf.write_float_le(*coordinate));
            }
        }
        buf.write_unsigned_var_int(self.names.len() as u32);
        for (name, index) in &self.names {
            buf.write_string(name);
            buf.extend_from_slice(&index.to_le_bytes());
        }
        if version >= 944 {
            buf.extend_from_slice(&self.custom_shape_count.to_le_bytes());
        }
        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let shapes = read_list(buf, |buf| {
            Ok(VoxelShape {
                size: [buf.read_u8()?, buf.read_u8()?, buf.read_u8()?],
                cells: buf.read_byte_array()?,
                x_coordinates: read_list(buf, |buf| buf.read_float_le())?,
                y_coordinates: read_list(buf, |buf| buf.read_float_le())?,
                z_coordinates: read_list(buf, |buf| buf.read_float_le())?,
            })
        })?;
        let names = read_list(buf, |buf| Ok((buf.read_string()?, read_u16(buf)?)))?;
        let custom_shape_count = if version >= 944 { read_u16(buf)? } else { 0 };
        Ok(Self { shapes, names, custom_shape_count })
    }
}

fn read_list<T>(
    buf: &mut Bytes,
    mut read: impl FnMut(&mut Bytes) -> Result<T, ProtocolError>,
) -> Result<Vec<T>, ProtocolError> {
    let count = buf.read_unsigned_var_int()?;
    (0..count).map(|_| read(buf)).collect()
}

fn read_u16(buf: &mut Bytes) -> Result<u16, ProtocolError> {
    Ok(u16::from_le_bytes([buf.read_u8()?, buf.read_u8()?]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shapes_and_names_are_written() {
        let packet = VoxelShapesPacket {
            shapes: vec![VoxelShape {
                size: [1, 2, 3],
                cells: vec![7, 8],
                x_coordinates: vec![1.0],
                y_coordinates: vec![],
                z_coordinates: vec![0.5, 2.0],
            }],
            names: vec![("a".to_string(), 258)],
            custom_shape_count: 5,
        };
        let shape = b"\x01\x01\x02\x03\x02\x07\x08\x01\0\0\x80\x3f\0\x02\0\0\0\x3f\0\0\0\x40\x01\x01a\x02\x01";
        for (version, count) in [(924, &b""[..]), (944, b"\x05\0")] {
            let mut buf = BytesMut::new();
            packet.serialize(&mut buf, version).unwrap();
            assert_eq!(buf[..], [shape, count].concat());

            let mut buf = buf.freeze();
            let read = VoxelShapesPacket::deserialize(&mut buf, version).unwrap();
            assert!(buf.is_empty());
            let custom_shape_count = if version == 944 { 5 } else { 0 };
            assert_eq!(read, VoxelShapesPacket { custom_shape_count, ..packet.clone() });
        }
    }

    #[test]
    fn a_count_without_shapes_is_an_error() {
        let mut buf = Bytes::from_static(b"\xff\xff\xff\xff\x0f\x01");
        assert!(VoxelShapesPacket::deserialize(&mut buf, 944).is_err());
    }
}
