//! Shows a cube with a text, or removes all of them
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ClientboundDebugRendererPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ClientboundDebugRendererPacket.java

use bytes::{BufMut, Bytes, BytesMut};

use super::VersionedPacket;
use crate::types::{ProtocolError, ProtocolResult, VarIntRead, VarIntWrite, Vector3f};
use crate::wire::{need, Codec, I32Le, Wire};

crate::wire::wire_enum! {
    pub enum ClientboundDebugRendererType {
        Invalid = 0,
        ClearDebugMarkers = 1,
        AddDebugMarkerCube = 2,
    }
}

const TYPE_NAMES: [&str; 3] = ["invalid", "cleardebugmarkers", "adddebugmarkercube"];

/// Everything but the type is for `AddDebugMarkerCube`. The colors go from 0 to 1.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ClientboundDebugRendererPacket {
    pub debug_marker_type: ClientboundDebugRendererType,
    pub marker_text: String,
    pub marker_position: Vector3f,
    pub marker_color_red: f32,
    pub marker_color_green: f32,
    pub marker_color_blue: f32,
    pub marker_color_alpha: f32,
    /// In milliseconds
    pub marker_duration: i64,
}

impl VersionedPacket for ClientboundDebugRendererPacket {
    fn packet_id() -> u32 {
        164
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        let marker = self.debug_marker_type == ClientboundDebugRendererType::AddDebugMarkerCube;
        if version >= 2225 {
            buf.write_string(TYPE_NAMES[self.debug_marker_type as usize]);
            buf.write_bool(marker);
        } else {
            I32Le::write(&self.debug_marker_type, buf, version)?;
        }
        if !marker {
            return Ok(());
        }
        buf.write_string(&self.marker_text);
        self.marker_position.write(buf, version)?;
        let (red, green, blue, alpha) =
            (self.marker_color_red, self.marker_color_green, self.marker_color_blue, self.marker_color_alpha);
        if version >= 2225 {
            let byte = |color: f32| (color.clamp(0.0, 1.0) * 255.0).round() as u32;
            buf.put_u32_le(byte(alpha) << 24 | byte(red) << 16 | byte(green) << 8 | byte(blue));
        } else {
            for color in [red, green, blue, alpha] {
                buf.put_f32(color);
            }
        }
        self.marker_duration.write(buf, version)
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> ProtocolResult<Self> {
        let (debug_marker_type, marker) = if version >= 2225 {
            let name = buf.read_string()?;
            let id = TYPE_NAMES.iter().position(|known| *known == name);
            let debug_marker_type = id.and_then(|id| ClientboundDebugRendererType::from_id(id as i64));
            let unknown = || ProtocolError::DeserializeError(format!("unknown debug marker type {name}"));
            (debug_marker_type.ok_or_else(unknown)?, buf.read_bool()?)
        } else {
            let debug_marker_type = I32Le::read(buf, version)?;
            (debug_marker_type, debug_marker_type == ClientboundDebugRendererType::AddDebugMarkerCube)
        };
        let mut packet = Self { debug_marker_type, ..Default::default() };
        if !marker {
            return Ok(packet);
        }
        packet.marker_text = buf.read_string()?;
        packet.marker_position = Vector3f::read(buf, version)?;
        let [red, green, blue, alpha] = if version >= 2225 {
            let color = u32::read(buf, version)?;
            [16, 8, 0, 24].map(|shift| (color >> shift & 0xff) as f32 / 255.0)
        } else {
            need(buf, 16)?;
            [0; 4].map(|_| bytes::Buf::get_f32(buf))
        };
        (packet.marker_color_red, packet.marker_color_green) = (red, green);
        (packet.marker_color_blue, packet.marker_color_alpha) = (blue, alpha);
        packet.marker_duration = i64::read(buf, version)?;
        Ok(packet)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(packet: &ClientboundDebugRendererPacket, version: i32) -> Vec<u8> {
        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, version).unwrap();
        assert_eq!(&ClientboundDebugRendererPacket::deserialize(&mut buf.clone().freeze(), version).unwrap(), packet);
        buf.to_vec()
    }

    #[test]
    fn the_type_is_an_int_and_a_name_since_2225() {
        let clear = ClientboundDebugRendererPacket {
            debug_marker_type: ClientboundDebugRendererType::ClearDebugMarkers,
            ..Default::default()
        };
        assert_eq!(bytes(&clear, 2169), [1, 0, 0, 0]);
        assert_eq!(bytes(&clear, 2225), [&[17][..], b"cleardebugmarkers", &[0]].concat());
    }

    #[test]
    fn the_color_is_one_number_since_2225() {
        let cube = ClientboundDebugRendererPacket {
            debug_marker_type: ClientboundDebugRendererType::AddDebugMarkerCube,
            marker_text: "t".into(),
            marker_color_red: 1.0,
            marker_color_alpha: 1.0,
            marker_duration: 5,
            ..Default::default()
        };
        let zero = [0; 12];
        let (one, none) = ([0x3f, 0x80, 0, 0], [0; 4]);
        let duration = [5, 0, 0, 0, 0, 0, 0, 0];
        assert_eq!(
            bytes(&cube, 2169),
            [&[2, 0, 0, 0, 1, b't'][..], &zero, &one, &none, &none, &one, &duration].concat()
        );
        assert_eq!(
            bytes(&cube, 2225),
            [&[18][..], b"adddebugmarkercube", &[1, 1, b't'], &zero, &[0, 0, 0xff, 0xff], &duration].concat()
        );
    }
}
