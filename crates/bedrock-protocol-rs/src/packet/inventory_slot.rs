//! Ported from: org/cloudburstmc/protocol/bedrock/packet/InventorySlotPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/InventorySlotPacket.java

use crate::wire::prelude::*;
use bytes::{Bytes, BytesMut};

use crate::packet::VersionedPacket;
use crate::types::{FullContainerName, ItemData, ProtocolResult};
use crate::wire::{Codec, NetworkItemStack, Opt, Own, VarUint};

/// One item of a container
#[derive(Debug, Clone, Default)]
pub struct InventorySlotPacket {
    pub container_id: u32,
    pub slot: u32,
    pub container_name_data: Option<FullContainerName>,
    pub storage_item: Option<ItemData>,
    pub item: ItemData,
}

impl InventorySlotPacket {
    pub fn new(container_id: u32, slot: u32, item: ItemData) -> Self {
        Self {
            container_id,
            slot,
            item,
            container_name_data: Some(FullContainerName::default()),
            storage_item: Some(ItemData::AIR),
        }
    }
}

impl VersionedPacket for InventorySlotPacket {
    fn packet_id() -> u32 {
        50
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        VarUint::write(&self.container_id, buf, version)?;
        VarUint::write(&self.slot, buf, version)?;
        if version >= 975 {
            self.container_name_data.write(buf, version)?;
            Opt::<NetworkItemStack>::write(&self.storage_item, buf, version)?;
        } else {
            self.container_name_data.clone().unwrap_or_default().write(buf, version)?;
            self.storage_item.as_ref().unwrap_or(&ItemData::AIR).write(buf, version)?;
        }
        NetworkItemStack::write(&self.item, buf, version)
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> ProtocolResult<Self> {
        let (container_id, slot) = (VarUint::read(buf, version)?, VarUint::read(buf, version)?);
        let (container_name_data, storage_item) = if version >= 975 {
            (Own::read(buf, version)?, Opt::<NetworkItemStack>::read(buf, version)?)
        } else {
            (Some(Own::read(buf, version)?), Some(Own::read(buf, version)?))
        };
        Ok(Self { container_id, slot, container_name_data, storage_item, item: NetworkItemStack::read(buf, version)? })
    }
}
