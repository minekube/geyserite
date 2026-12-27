//! Ported from: org/cloudburstmc/protocol/bedrock/packet/CreativeContentPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/CreativeContentPacket.java

use crate::wire::prelude::*;
use bytes::{Bytes, BytesMut};

use crate::types::{ItemData, ProtocolResult};
use crate::wire::{Codec, I32Le, U8};

wire_enum! {
    pub enum CreativeItemCategory {
        All = 0,
        Construction = 1,
        Nature = 2,
        Equipment = 3,
        Items = 4,
        ItemCommandOnly = 5,
        Undefined = 6,
    }
}

/// An int before 2168
struct Category;
impl Codec<CreativeItemCategory> for Category {
    fn write(value: &CreativeItemCategory, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        if version >= 2168 {
            U8::write(value, buf, version)
        } else {
            I32Le::write(value, buf, version)
        }
    }

    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<CreativeItemCategory> {
        if version >= 2168 {
            U8::read(buf, version)
        } else {
            I32Le::read(buf, version)
        }
    }
}

/// Items that are folded together under an icon
#[derive(Wire, Debug, Clone, Default)]
pub struct CreativeItemGroup {
    #[wire(Category)]
    pub category: CreativeItemCategory,
    pub name: String,
    #[wire(ItemInstance)]
    pub icon: ItemData,
}

impl CreativeItemGroup {
    pub fn new(category: CreativeItemCategory, name: impl Into<String>, icon: ItemData) -> Self {
        Self { category, name: name.into(), icon }
    }
}

#[derive(Wire, Debug, Clone, Default)]
pub struct CreativeItemData {
    #[wire(VarUint)]
    pub net_id: u32,
    #[wire(ItemInstance)]
    pub item: ItemData,
    #[wire(VarUint)]
    pub group_id: u32,
}

impl CreativeItemData {
    pub fn with_group(item: ItemData, net_id: u32, group_id: u32) -> Self {
        Self { net_id, item, group_id }
    }
}

/// The items of the creative inventory
#[derive(BedrockPacket, Debug, Clone, Default)]
#[packet(id = 145, internal = true)]
pub struct CreativeContentPacket {
    #[wire(List<Own, { limits::CLIENTBOUND_LIST }>)]
    pub groups: Vec<CreativeItemGroup>,
    #[wire(List<Own, { limits::CLIENTBOUND_LIST }>)]
    pub contents: Vec<CreativeItemData>,
}

impl CreativeContentPacket {
    pub fn with_groups(groups: Vec<CreativeItemGroup>, contents: Vec<CreativeItemData>) -> Self {
        Self { groups, contents }
    }
}
