//! Structure block update packet.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/StructureBlockUpdatePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/StructureBlockUpdatePacket.java

use std::any::Any; use bytes::{BufMut, Bytes, BytesMut}; use crate::packet::{BedrockPacket,BedrockPacketType,VersionedPacket}; use crate::types::{read_structure_settings,write_structure_settings,ProtocolError,StructureBlockType,StructureRedstoneSaveMode,StructureSettings,VarIntRead,VarIntWrite,Vector3i};
#[derive(Debug,Clone,Default)]pub struct StructureBlockUpdatePacket{pub block_position:Vector3i,pub name:String,pub filtered_name:String,pub data_field:String,pub including_players:bool,pub bounding_box_visible:bool,pub structure_type:StructureBlockType,pub settings:StructureSettings,pub redstone_save_mode:StructureRedstoneSaveMode,pub powered:bool,pub waterlogged:bool}
impl StructureBlockUpdatePacket{pub const PACKET_ID:u32=90;}
impl BedrockPacket for StructureBlockUpdatePacket{fn packet_type(&self)->BedrockPacketType{BedrockPacketType::Unknown}fn as_any(&self)->&dyn Any{self}fn as_any_mut(&mut self)->&mut dyn Any{self}}
impl VersionedPacket for StructureBlockUpdatePacket{fn packet_id()->u32{Self::PACKET_ID}fn serialize(&self,b:&mut BytesMut,v:i32)->Result<(),ProtocolError>{self.block_position.serialize_block_position(b, v);if v<361{return self.serialize_v291(b)}b.write_string(&self.name);if v>=776{b.write_string(&self.filtered_name)}b.write_string(&self.data_field);b.write_bool(self.including_players);b.write_bool(self.bounding_box_visible);b.write_var_int(self.structure_type as i32);write_structure_settings(b,&self.settings,v);if v>=2168{b.put_u8(self.redstone_save_mode as u8)}else if v>=388{b.write_var_int(self.redstone_save_mode as i32)}b.write_bool(self.powered);if v>=554{b.write_bool(self.waterlogged)}Ok(())}fn deserialize(b:&mut Bytes,v:i32)->Result<Self,ProtocolError>{let block_position=Vector3i::deserialize_block_position(b, v)?;if v<361{return Self::deserialize_v291(b,block_position)}let name=b.read_string()?;let filtered_name=if v>=776{b.read_string()?}else{String::new()};let data_field=b.read_string()?;let including_players=b.read_bool()?;let bounding_box_visible=b.read_bool()?;let structure_type=StructureBlockType::from_ordinal(b.read_var_int()?)?;let settings=read_structure_settings(b,v)?;let redstone_save_mode=if v>=2168{StructureRedstoneSaveMode::from_ordinal(b.read_u8()? as i32)?}else if v>=388{StructureRedstoneSaveMode::from_ordinal(b.read_var_int()?)?}else{StructureRedstoneSaveMode::SavesToDisk};let powered=b.read_bool()?;let waterlogged=if v>=554{b.read_bool()?}else{false};Ok(Self{block_position,name,filtered_name,data_field,including_players,bounding_box_visible,structure_type,settings,redstone_save_mode,powered,waterlogged})}}
impl StructureBlockUpdatePacket{fn serialize_v291(&self,b:&mut BytesMut)->Result<(),ProtocolError>{b.write_unsigned_var_int(self.structure_type as u32);b.write_string(&self.name);b.write_string(&self.name);self.settings.offset.serialize_block_position(b, 291);self.settings.size.serialize_block_position(b, 291);b.write_bool(!self.settings.ignoring_entities);b.write_bool(self.settings.ignoring_blocks);b.write_bool(self.including_players);b.write_bool(false);b.put_f32_le(self.settings.integrity_value);b.write_unsigned_var_int(self.settings.integrity_seed as u32);b.write_unsigned_var_int(self.settings.mirror as u32);b.write_unsigned_var_int(self.settings.rotation as u32);b.write_bool(self.settings.ignoring_entities);b.write_bool(true);let min=Vector3i::new(self.block_position.x+self.settings.offset.x,self.block_position.y+self.settings.offset.y,self.block_position.z+self.settings.offset.z);min.serialize_var(b);Vector3i::new(min.x+self.settings.size.x,min.y+self.settings.size.y,min.z+self.settings.size.z).serialize_var(b);b.write_bool(self.bounding_box_visible);b.write_bool(self.powered);Ok(())}fn deserialize_v291(b:&mut Bytes,block_position:Vector3i)->Result<Self,ProtocolError>{let structure_type=StructureBlockType::from_ordinal(b.read_unsigned_var_int()? as i32)?;let name=b.read_string()?;let data_field=b.read_string()?;let offset=Vector3i::deserialize_block_position(b, 291)?;let size=Vector3i::deserialize_block_position(b, 291)?;let _include_entities=b.read_bool()?;let ignore_blocks=!b.read_bool()?;let including_players=b.read_bool()?;let _show_air=b.read_bool()?;let integrity_value=b.read_float_le()?;let integrity_seed=b.read_unsigned_var_int()? as i32;let mirror=crate::types::StructureMirror::from_ordinal(b.read_unsigned_var_int()? as i32)?;let rotation=crate::types::StructureRotation::from_ordinal(b.read_unsigned_var_int()? as i32)?;let ignoring_entities=b.read_bool()?;let _ignore_structure_blocks=b.read_bool()?;let _min=Vector3i::deserialize_var(b)?;let _max=Vector3i::deserialize_var(b)?;let bounding_box_visible=b.read_bool()?;let powered=b.read_bool()?;let settings=StructureSettings{ignoring_entities,ignoring_blocks:ignore_blocks,size,offset,integrity_value,integrity_seed,rotation,mirror,..Default::default()};Ok(Self{block_position,name,filtered_name:String::new(),data_field,including_players,bounding_box_visible,structure_type,settings,redstone_save_mode:StructureRedstoneSaveMode::SavesToDisk,powered,waterlogged:false})}}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_packet(redstone_save_mode: StructureRedstoneSaveMode) -> StructureBlockUpdatePacket {
        StructureBlockUpdatePacket {
            block_position: Vector3i::new(1, 2, 3),
            name: "structure".to_string(),
            filtered_name: "filtered".to_string(),
            data_field: "data".to_string(),
            including_players: true,
            bounding_box_visible: true,
            structure_type: StructureBlockType::Data,
            settings: StructureSettings::default(),
            redstone_save_mode,
            powered: false,
            waterlogged: true,
        }
    }

    #[test]
    fn test_redstone_save_mode_is_varint_before_v2168() {
        let packet = sample_packet(StructureRedstoneSaveMode::SavesToMemory);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 776).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = StructureBlockUpdatePacket::deserialize(&mut read_buf, 776).unwrap();
        assert!(read_buf.is_empty());
        assert_eq!(decoded.redstone_save_mode, StructureRedstoneSaveMode::SavesToMemory);
    }

    #[test]
    fn test_redstone_save_mode_is_fixed_byte_at_v2168() {
        let packet = sample_packet(StructureRedstoneSaveMode::SavesToMemory);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 2168).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = StructureBlockUpdatePacket::deserialize(&mut read_buf, 2168).unwrap();
        assert!(read_buf.is_empty());
        assert_eq!(decoded.redstone_save_mode, StructureRedstoneSaveMode::SavesToMemory);
        assert_eq!(decoded.name, "structure");
        assert_eq!(decoded.filtered_name, "filtered");
        assert!(decoded.waterlogged);
    }
}
