//! Structure template data request packet.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/StructureTemplateDataRequestPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/StructureTemplateDataRequestPacket.java

use bytes::{Buf, BufMut, Bytes, BytesMut}; use crate::packet::VersionedPacket; use crate::types::{read_structure_settings,write_structure_settings,ProtocolError,StructureSettings,StructureTemplateRequestOperation,VarIntRead,VarIntWrite,Vector3i};
#[derive(Debug,Clone,Default)]pub struct StructureTemplateDataRequestPacket{pub name:String,pub position:Vector3i,pub settings:StructureSettings,pub operation:StructureTemplateRequestOperation}
impl StructureTemplateDataRequestPacket{pub const PACKET_ID:u32=132;}
impl VersionedPacket for StructureTemplateDataRequestPacket{fn packet_id()->u32{Self::PACKET_ID}fn serialize(&self,b:&mut BytesMut,v:i32)->Result<(),ProtocolError>{if v<361{return Err(ProtocolError::SerializeError("StructureTemplateDataRequestPacket requires Bedrock v361".into()))}b.write_string(&self.name);self.position.serialize_block_position(b, v);write_structure_settings(b,&self.settings,v);b.put_u8(self.operation as u8);Ok(())}fn deserialize(b:&mut Bytes,v:i32)->Result<Self,ProtocolError>{if v<361{return Err(ProtocolError::DeserializeError("StructureTemplateDataRequestPacket requires Bedrock v361".into()))}let name=b.read_string_max(256)?;let position=Vector3i::deserialize_block_position(b, v)?;let settings=read_structure_settings(b,v)?;if !b.has_remaining(){return Err(ProtocolError::BufferUnderflow)}let operation=StructureTemplateRequestOperation::from_ordinal(b.get_u8() as i32)?;Ok(Self{name,position,settings,operation})}}
