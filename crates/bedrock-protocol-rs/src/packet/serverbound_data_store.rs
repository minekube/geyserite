//! The client changes a data store
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ServerboundDataStorePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ServerboundDataStorePacket.java

use bytes::{Bytes, BytesMut};

use crate::types::{DataStoreUpdate, DataStoreValue, ProtocolResult};
use crate::wire::prelude::*;
use crate::wire::{check_len, Codec};

/// The texts of a client have limits
struct LimitedUpdate;
impl Codec<DataStoreUpdate> for LimitedUpdate {
    fn write(update: &DataStoreUpdate, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        update.write(buf, version)
    }
    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<DataStoreUpdate> {
        let update = DataStoreUpdate::read(buf, version)?;
        let max = if version >= 2259 { 2000 } else { 1000 };
        for text in [&update.data_store_name, &update.property, &update.path] {
            check_len(text.len(), max)?;
        }
        if let DataStoreValue::String(text) = &update.data {
            check_len(text.len(), 5000)?;
        }
        Ok(update)
    }
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 332, internal = true)]
pub struct ServerboundDataStorePacket {
    #[wire(LimitedUpdate)]
    pub update: DataStoreUpdate,
}
