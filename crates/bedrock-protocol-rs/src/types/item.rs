//! Item stacks and the ways they are written
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/data/inventory/ItemData.java,
//!              org/cloudburstmc/protocol/bedrock/codec/v431/BedrockCodecHelper_v431.java,
//!              org/cloudburstmc/protocol/bedrock/codec/v975/BedrockCodecHelper_v975.java,
//!              org/cloudburstmc/protocol/bedrock/codec/v2168/BedrockCodecHelper_v2168.java
//! Link: https://github.com/CloudburstMC/Protocol/tree/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/codec

use bytes::{Buf, BufMut, Bytes, BytesMut};

use super::nbt::read_nbt_compound_raw;
use super::{ProtocolError, ProtocolResult, VarIntRead, VarIntWrite};
use crate::wire::{check_len, limits, read_entries, Codec, Wire};

/// The one item with a trailing `blockingTicks` in its user data, in every format. Whoever makes
/// an [`ItemData`] from an identifier must set [`ItemData::has_blocking_ticks`] for it, because
/// this crate only knows runtime ids.
pub const BLOCKING_ITEM_IDENTIFIER: &str = "minecraft:shield";

/// An item stack. The runtime id 0 is air.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ItemData {
    pub runtime_id: i32,
    pub damage: i32,
    pub count: u16,
    pub net_id: i32,
    pub using_net_id: bool,
    /// The whole root tag in little endian NBT, or nothing
    pub nbt_data: Vec<u8>,
    pub can_place: Vec<String>,
    pub can_break: Vec<String>,
    pub block_runtime_id: i32,
    pub blocking_ticks: i64,
    /// Whether this is the [`BLOCKING_ITEM_IDENTIFIER`]
    pub has_blocking_ticks: bool,
}

impl ItemData {
    pub const AIR: ItemData = ItemData {
        runtime_id: 0,
        damage: 0,
        count: 0,
        net_id: 0,
        using_net_id: false,
        nbt_data: Vec::new(),
        can_place: Vec::new(),
        can_break: Vec::new(),
        block_runtime_id: 0,
        blocking_ticks: 0,
        has_blocking_ticks: false,
    };

    pub fn air() -> Self {
        Self::AIR
    }

    pub fn is_air(&self) -> bool {
        self.runtime_id == 0
    }

    pub fn new(runtime_id: i32, count: u16, damage: i32) -> Self {
        Self { runtime_id, damage, count, ..Self::AIR }
    }

    /// The tag, the blocks it can be placed on or break, and the ticks of a shield
    pub(crate) fn write_user_data(&self, buf: &mut BytesMut) -> ProtocolResult<()> {
        let blocks = [&self.can_place, &self.can_break];
        let names: usize = blocks.into_iter().flatten().map(|block| 2 + block.len()).sum();
        let nbt = if self.nbt_data.is_empty() { 2 } else { 3 + self.nbt_data.len() };
        let ticks = if self.has_blocking_ticks { 8 } else { 0 };
        buf.write_unsigned_var_int((nbt + 2 * 4 + names + ticks) as u32);

        if self.nbt_data.is_empty() {
            buf.put_i16_le(0);
        } else {
            buf.put_i16_le(-1);
            buf.put_u8(1);
            buf.extend_from_slice(&self.nbt_data);
        }
        for blocks in blocks {
            buf.put_i32_le(blocks.len() as i32);
            for block in blocks {
                let len = u16::try_from(block.len())
                    .map_err(|_| ProtocolError::SerializeError(format!("Block name of {} bytes", block.len())))?;
                buf.put_u16_le(len);
                buf.extend_from_slice(block.as_bytes());
            }
        }
        if self.has_blocking_ticks {
            buf.put_i64_le(self.blocking_ticks);
        }
        Ok(())
    }

    pub(crate) fn read_user_data(&mut self, buf: &mut Bytes) -> ProtocolResult<()> {
        let len = buf.read_unsigned_var_int()? as usize;
        if buf.remaining() < len {
            return Err(ProtocolError::BufferUnderflow);
        }
        let mut data = buf.split_to(len);
        if data.is_empty() {
            return Ok(());
        }
        let nbt_size = data.read_i16_le()?;
        if nbt_size == -1 {
            let tags = data.read_u8()?;
            if tags != 1 {
                return Err(ProtocolError::DeserializeError(format!("Expected 1 tag but got {tags}")));
            }
        }
        if nbt_size == -1 || nbt_size > 0 {
            self.nbt_data = read_nbt_compound_raw(&mut data, limits::ITEM_NBT)?;
        }
        for blocks in [&mut self.can_place, &mut self.can_break] {
            let len = check_len(data.read_i32_le()? as usize, limits::LIST)?;
            *blocks = read_entries(&mut data, len, |data| {
                let len = check_len(data.read_u16_le()? as usize, limits::ITEM_STACK_TAG)?;
                if data.remaining() < len {
                    return Err(ProtocolError::BufferUnderflow);
                }
                Ok(String::from_utf8_lossy(&data.split_to(len)).into_owned())
            })?;
        }
        // Java looks at the identifier here; only a shield has these 8 bytes.
        if data.remaining() >= 8 {
            self.has_blocking_ticks = true;
            self.blocking_ticks = data.get_i64_le();
        }
        Ok(())
    }
}

/// `writeItem` and `writeNetItem`
impl Wire for ItemData {
    fn write(&self, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        if version >= 2168 {
            return NetworkItemStack::write(self, buf, version);
        }
        if self.is_air() {
            buf.put_u8(0);
            return Ok(());
        }
        buf.write_var_int(self.runtime_id);
        buf.put_u16_le(self.count);
        buf.write_unsigned_var_int(self.damage as u32);
        buf.write_bool(self.using_net_id);
        if self.using_net_id {
            buf.write_var_int(self.net_id);
        }
        buf.write_var_int(self.block_runtime_id);
        self.write_user_data(buf)
    }

    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<Self> {
        if version >= 2168 {
            return NetworkItemStack::read(buf, version);
        }
        let mut item = Self { runtime_id: buf.read_var_int()?, ..Self::AIR };
        if item.is_air() {
            return Ok(item);
        }
        item.count = buf.read_u16_le()?;
        item.damage = buf.read_unsigned_var_int()? as i32;
        item.using_net_id = buf.read_bool()?;
        if item.using_net_id {
            item.net_id = buf.read_var_int()?;
        }
        item.block_runtime_id = buf.read_var_int()?;
        item.read_user_data(buf)?;
        Ok(item)
    }
}

/// `writeNetworkItemStackDescriptor`
pub struct NetworkItemStack;
impl Codec<ItemData> for NetworkItemStack {
    fn write(item: &ItemData, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        if version < 975 {
            return item.write(buf, version);
        }
        buf.put_i16_le(item.runtime_id as i16);
        buf.put_u16_le(item.count);
        buf.write_unsigned_var_int(item.damage as u32);
        buf.write_bool(item.using_net_id);
        if item.using_net_id {
            if version < 2168 {
                buf.write_unsigned_var_int(0);
            }
            buf.write_var_int(item.net_id);
        }
        if item.is_air() {
            buf.put_slice(&[0, 0]);
            return Ok(());
        }
        buf.write_unsigned_var_int(item.block_runtime_id as u32);
        item.write_user_data(buf)
    }

    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<ItemData> {
        if version < 975 {
            return ItemData::read(buf, version);
        }
        let mut item = ItemData {
            runtime_id: buf.read_i16_le()? as i32,
            count: buf.read_u16_le()?,
            damage: buf.read_unsigned_var_int()? as i32,
            using_net_id: buf.read_bool()?,
            ..ItemData::AIR
        };
        if item.using_net_id {
            if version < 2168 {
                let kind = buf.read_unsigned_var_int()?;
                if kind > 2 {
                    return Err(ProtocolError::InvalidEnumValue(kind as i32));
                }
            }
            item.net_id = buf.read_var_int()?;
        }
        item.block_runtime_id = buf.read_unsigned_var_int()? as i32;
        item.read_user_data(buf)?;
        if item.is_air() {
            item.block_runtime_id = 0;
        }
        Ok(item)
    }
}

/// For the packets that changed from `writeItem` to `writeNetworkItemStackDescriptor` in `SINCE`
pub struct StackSince<const SINCE: i32>;
impl<const SINCE: i32> Codec<ItemData> for StackSince<SINCE> {
    fn write(item: &ItemData, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        if version >= SINCE {
            NetworkItemStack::write(item, buf, version)
        } else {
            item.write(buf, version)
        }
    }

    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<ItemData> {
        if version >= SINCE {
            NetworkItemStack::read(buf, version)
        } else {
            ItemData::read(buf, version)
        }
    }
}

/// `writeItemInstance`: an item stack without a net id
pub struct ItemInstance;
impl Codec<ItemData> for ItemInstance {
    fn write(item: &ItemData, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        buf.write_var_int(item.runtime_id);
        if version < 2168 && item.is_air() {
            return Ok(());
        }
        buf.put_u16_le(item.count);
        buf.write_unsigned_var_int(item.damage as u32);
        if item.is_air() {
            buf.put_slice(&[0, 0]);
            return Ok(());
        }
        buf.write_var_int(item.block_runtime_id);
        item.write_user_data(buf)
    }

    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<ItemData> {
        let mut item = ItemData { runtime_id: buf.read_var_int()?, ..ItemData::AIR };
        if version < 2168 && item.is_air() {
            return Ok(item);
        }
        item.count = buf.read_u16_le()?;
        item.damage = buf.read_unsigned_var_int()? as i32;
        item.block_runtime_id = buf.read_var_int()?;
        item.read_user_data(buf)?;
        if item.is_air() {
            item.block_runtime_id = 0;
        }
        Ok(item)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shield() -> ItemData {
        ItemData {
            can_place: vec!["stone".into()],
            nbt_data: vec![10, 0, 0, 0],
            using_net_id: true,
            net_id: 7,
            block_runtime_id: -1,
            blocking_ticks: 3,
            has_blocking_ticks: true,
            ..ItemData::new(-2, 1, 5)
        }
    }

    fn user_data() -> Vec<u8> {
        let mut data = vec![0xFF, 0xFF, 1, 10, 0, 0, 0, 1, 0, 0, 0, 5, 0];
        data.extend(b"stone");
        data.extend([0, 0, 0, 0, 3, 0, 0, 0, 0, 0, 0, 0]);
        data.insert(0, data.len() as u8);
        data
    }

    fn check<C: Codec<ItemData>>(version: i32, head: &[u8]) {
        let mut buf = BytesMut::new();
        C::write(&shield(), &mut buf, version).unwrap();
        assert_eq!(buf.as_ref(), [head, &user_data()].concat(), "{version}");
        let read = C::read(&mut buf.clone().freeze(), version).unwrap();
        assert_eq!(read.nbt_data, shield().nbt_data);
        assert_eq!((read.blocking_ticks, read.block_runtime_id, read.runtime_id), (3, -1, -2));
        for len in 0..buf.len() {
            assert!(C::read(&mut buf.clone().freeze().slice(..len), version).is_err(), "{version} {len}");
        }
    }

    #[test]
    fn a_stack_changes_with_975_and_2168() {
        check::<NetworkItemStack>(944, &[3, 1, 0, 5, 1, 14, 1]);
        check::<NetworkItemStack>(1001, &[0xFE, 0xFF, 1, 0, 5, 1, 0, 14, 0xFF, 0xFF, 0xFF, 0xFF, 0x0F]);
        check::<NetworkItemStack>(2168, &[0xFE, 0xFF, 1, 0, 5, 1, 14, 0xFF, 0xFF, 0xFF, 0xFF, 0x0F]);
    }

    /// Such as an item that the client doesn't know. Java writes it although its id is that of air.
    #[test]
    fn air_can_have_a_count_and_a_net_id() {
        let air = ItemData { using_net_id: true, net_id: 7, ..ItemData::new(0, 3, 0) };
        for (version, expected) in
            [(944, &[0][..]), (1001, &[0, 0, 3, 0, 0, 1, 0, 14, 0, 0]), (2225, &[0, 0, 3, 0, 0, 1, 14, 0, 0])]
        {
            let mut buf = BytesMut::new();
            NetworkItemStack::write(&air, &mut buf, version).unwrap();
            assert_eq!(buf.as_ref(), expected, "{version}");
            let expected = if version < 975 { ItemData::AIR } else { air.clone() };
            assert_eq!(NetworkItemStack::read(&mut buf.freeze(), version).unwrap(), expected, "{version}");
        }
    }

    #[test]
    fn a_plain_item_changes_with_2168() {
        check::<crate::wire::Own>(1001, &[3, 1, 0, 5, 1, 14, 1]);
        check::<crate::wire::Own>(2168, &[0xFE, 0xFF, 1, 0, 5, 1, 14, 0xFF, 0xFF, 0xFF, 0xFF, 0x0F]);
        check::<ItemInstance>(1001, &[3, 1, 0, 5, 1]);
    }

    #[test]
    fn air_is_one_byte_until_the_formats_changed() {
        let write = |codec: fn(&ItemData, &mut BytesMut, i32) -> ProtocolResult<()>, version| {
            let mut buf = BytesMut::new();
            codec(&ItemData::AIR, &mut buf, version).unwrap();
            buf.to_vec()
        };
        assert_eq!(write(ItemInstance::write, 1001), [0]);
        assert_eq!(write(ItemInstance::write, 2168), [0; 6]);
        assert_eq!(write(NetworkItemStack::write, 944), [0]);
        assert_eq!(write(NetworkItemStack::write, 975), [0; 8]);
    }

    #[test]
    fn the_blocks_are_limited() {
        let item = |count: usize, name: usize| {
            let item = ItemData { can_break: vec!["x".repeat(name); count], ..ItemData::new(1, 1, 0) };
            let mut buf = BytesMut::new();
            item.write(&mut buf, 2169).unwrap();
            ItemData::read(&mut buf.freeze(), 2169)
        };
        assert!(item(1536, 64).is_ok());
        assert!(item(1537, 1).is_err());
        assert!(item(1, 65).is_err());
    }
}
