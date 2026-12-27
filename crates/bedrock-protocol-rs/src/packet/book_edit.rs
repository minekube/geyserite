//! The player writes into a book and quill
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/BookEditPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/BookEditPacket.java

use bytes::{Bytes, BytesMut};

use super::VersionedPacket;
use crate::types::{ProtocolResult, VarIntRead, VarIntWrite};
use crate::wire::{Codec, VarUint};

crate::wire::wire_enum! {
    pub enum BookEditAction {
        ReplacePage = 0,
        AddPage = 1,
        DeletePage = 2,
        SwapPages = 3,
        SignBook = 4,
    }
}

const MAX_TEXT_LENGTH: usize = 768;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct BookEditPacket {
    pub action: BookEditAction,
    pub inventory_slot: i32,
    pub page_number: i32,
    /// For `SwapPages`
    pub secondary_page_number: i32,
    pub text: String,
    pub photo_name: String,
    /// For `SignBook`, like the author and the XUID
    pub title: String,
    pub author: String,
    pub xuid: String,
}

impl VersionedPacket for BookEditPacket {
    fn packet_id() -> u32 {
        97
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        buf.write_var_int(self.inventory_slot);
        VarUint::write(&self.action, buf, version)?;
        match self.action {
            BookEditAction::ReplacePage | BookEditAction::AddPage => {
                buf.write_var_int(self.page_number);
                buf.write_string(&self.text);
                buf.write_string(&self.photo_name);
            }
            BookEditAction::DeletePage => buf.write_var_int(self.page_number),
            BookEditAction::SwapPages => {
                buf.write_var_int(self.page_number);
                buf.write_var_int(self.secondary_page_number);
            }
            BookEditAction::SignBook => {
                buf.write_string(&self.title);
                buf.write_string(&self.author);
                buf.write_string(&self.xuid);
            }
        }
        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> ProtocolResult<Self> {
        let inventory_slot = buf.read_var_int()?;
        let mut packet = Self { inventory_slot, action: VarUint::read(buf, version)?, ..Default::default() };
        match packet.action {
            BookEditAction::ReplacePage | BookEditAction::AddPage => {
                packet.page_number = buf.read_var_int()?;
                packet.text = buf.read_string_max(MAX_TEXT_LENGTH)?;
                packet.photo_name = buf.read_string_max(MAX_TEXT_LENGTH)?;
            }
            BookEditAction::DeletePage => packet.page_number = buf.read_var_int()?,
            BookEditAction::SwapPages => {
                packet.page_number = buf.read_var_int()?;
                packet.secondary_page_number = buf.read_var_int()?;
            }
            BookEditAction::SignBook => {
                packet.title = buf.read_string_max(MAX_TEXT_LENGTH)?;
                packet.author = buf.read_string_max(MAX_TEXT_LENGTH)?;
                packet.xuid = buf.read_string_max(MAX_TEXT_LENGTH)?;
            }
        }
        Ok(packet)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(packet: &BookEditPacket) -> Vec<u8> {
        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 2169).unwrap();
        assert_eq!(&BookEditPacket::deserialize(&mut buf.clone().freeze(), 2169).unwrap(), packet);
        buf.to_vec()
    }

    #[test]
    fn every_action_has_the_bytes_of_cloudburst() {
        let packet = |action| BookEditPacket { action, inventory_slot: 2, ..Default::default() };
        let text =
            |action| BookEditPacket { page_number: 1, text: "t".into(), photo_name: "p".into(), ..packet(action) };
        assert_eq!(bytes(&text(BookEditAction::ReplacePage)), [4, 0, 2, 1, b't', 1, b'p']);
        assert_eq!(bytes(&text(BookEditAction::AddPage)), [4, 1, 2, 1, b't', 1, b'p']);
        assert_eq!(bytes(&BookEditPacket { page_number: 3, ..packet(BookEditAction::DeletePage) }), [4, 2, 6]);
        let swap = BookEditPacket { page_number: 3, secondary_page_number: 4, ..packet(BookEditAction::SwapPages) };
        assert_eq!(bytes(&swap), [4, 3, 6, 8]);
        let sign = BookEditPacket {
            title: "t".into(),
            author: "a".into(),
            xuid: "1".into(),
            ..packet(BookEditAction::SignBook)
        };
        assert_eq!(bytes(&sign), [4, 4, 1, b't', 1, b'a', 1, b'1']);
    }

    #[test]
    fn a_page_has_at_most_768_bytes() {
        let page = |len| BookEditPacket { text: "x".repeat(len), ..Default::default() };
        bytes(&page(768));
        let mut buf = BytesMut::new();
        page(769).serialize(&mut buf, 2169).unwrap();
        assert!(BookEditPacket::deserialize(&mut buf.freeze(), 2169).is_err());
    }
}
