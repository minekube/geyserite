//! Photos of the Education Edition
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/PhotoTransferPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/PhotoTransferPacket.java
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/CreatePhotoPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/CreatePhotoPacket.java

use crate::wire::prelude::*;

wire_enum! {
    pub enum PhotoType {
        Portfolio = 0,
        PhotoItem = 1,
        Book = 2,
    }
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 99, internal = true)]
pub struct PhotoTransferPacket {
    pub name: String,
    #[wire(ByteArray)]
    pub data: Vec<u8>,
    pub book_id: String,
    #[wire(U8)]
    pub photo_type: PhotoType,
    #[wire(U8)]
    pub source_type: PhotoType,
    pub owner_id: i64,
    pub new_photo_name: String,
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 171, internal = true)]
pub struct CreatePhotoPacket {
    pub id: i64,
    pub photo_name: String,
    pub photo_item_name: String,
}
