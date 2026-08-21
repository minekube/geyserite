//! Structure template data request packet.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/StructureTemplateDataRequestPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/StructureTemplateDataRequestPacket.java

use std::any::Any; use bytes::{Buf, BufMut, Bytes, BytesMut}; use crate::packet::{BedrockPacket,BedrockPacketType,VersionedPacket}; use crate::types::{read_structure_settings,write_structure_settings,ProtocolError,StructureSettings,StructureTemplateRequestOperation,VarIntRead,VarIntWrite,Vector3i};
#[derive(Debug,Clone,Default)]pub struct StructureTemplateDataRequestPacket{pub name:String,pub position:Vector3i,pub settings:StructureSettings,pub operation:StructureTemplateRequestOperation}
impl StructureTemplateDataRequestPacket{pub const PACKET_ID:u32=132;}
impl BedrockPacket for StructureTemplateDataRequestPacket{fn packet_type(&self)->BedrockPacketType{BedrockPacketType::Unknown}fn as_any(&self)->&dyn Any{self}fn as_any_mut(&mut self)->&mut dyn Any{self}}
impl VersionedPacket for StructureTemplateDataRequestPacket{fn packet_id()->u32{Self::PACKET_ID}fn serialize(&self,b:&mut BytesMut,v:i32)->Result<(),ProtocolError>{if v<361{return Err(ProtocolError::SerializeError("StructureTemplateDataRequestPacket requires Bedrock v361".into()))}b.write_string(&self.name);self.position.serialize_var(b);write_structure_settings(b,&self.settings,v);b.put_u8(self.operation as u8);Ok(())}fn deserialize(b:&mut Bytes,v:i32)->Result<Self,ProtocolError>{if v<361{return Err(ProtocolError::DeserializeError("StructureTemplateDataRequestPacket requires Bedrock v361".into()))}let name=b.read_string()?;let position=Vector3i::deserialize_var(b)?;let settings=read_structure_settings(b,v)?;if !b.has_remaining(){return Err(ProtocolError::BufferUnderflow)}let operation=StructureTemplateRequestOperation::from_ordinal(b.get_u8() as i32)?;Ok(Self{name,position,settings,operation})}}
