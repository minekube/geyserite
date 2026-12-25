//! The order of the resource packs
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ResourcePackStackPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ResourcePackStackPacket.java

use bytes::{Bytes, BytesMut};

use super::ExperimentData;
use crate::types::ProtocolResult;
use crate::wire::prelude::*;
use crate::wire::Codec;

#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct ResourcePackStackEntry {
    pub pack_id: String,
    pub version: String,
    pub sub_pack_name: String,
}

wire_enum! {
    pub enum EditorPackType {
        Core = 0,
        Annotation = 1,
    }
}

/// A byte with a bit for every type
struct EditorPackTypes;
impl Codec<Vec<EditorPackType>> for EditorPackTypes {
    fn write(types: &Vec<EditorPackType>, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        types.iter().fold(0u8, |bits, pack| bits | 1 << *pack as u8).write(buf, version)
    }
    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<Vec<EditorPackType>> {
        let bits = u8::read(buf, version)?;
        Ok(EditorPackType::ALL.iter().copied().filter(|pack| bits >> *pack as u8 & 1 == 1).collect())
    }
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 7, internal = true)]
pub struct ResourcePackStackPacket {
    pub forced_to_accept: bool,
    pub resource_packs: Vec<ResourcePackStackEntry>,
    pub game_version: String,
    #[wire(LeList<Own>)]
    pub experiments: Vec<ExperimentData>,
    pub experiments_previously_toggled: bool,
    #[until(2259)]
    pub has_editor_packs: bool,
    #[since(2259)]
    #[wire(EditorPackTypes)]
    pub editor_pack_types: Vec<EditorPackType>,
}
