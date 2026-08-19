//! Inventory content packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/InventoryContentPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/InventoryContentPacket.java
//!
//! Serializers:
//! - v291: org/cloudburstmc/protocol/bedrock/codec/v291/serializer/InventoryContentSerializer_v291.java
//! - v407: org/cloudburstmc/protocol/bedrock/codec/v407/serializer/InventoryContentSerializer_v407.java
//! - v712: org/cloudburstmc/protocol/bedrock/codec/v712/serializer/InventoryContentSerializer_v712.java
//! - v729: org/cloudburstmc/protocol/bedrock/codec/v729/serializer/InventoryContentSerializer_v729.java
//! - v748: org/cloudburstmc/protocol/bedrock/codec/v748/serializer/InventoryContentSerializer_v748.java
//!
//! Packet ID: 49
//!
//! Tier 2 packet: Complex item data serialization with version changes.
//! - v291: containerId + items (writeItem)
//! - v407: containerId + items (writeNetItem - adds netId)
//! - v712: adds dynamicId to end (partial containerNameData)
//! - v729: adds full containerNameData + dynamicContainerSize
//! - v748: replaces dynamicContainerSize with storageItem

use bytes::{Buf, BufMut, Bytes, BytesMut};

use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Container slot types
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/inventory/ContainerSlotType.java
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum ContainerSlotType {
    #[default]
    Unknown = 0,
    AnvilInput = 1,
    AnvilMaterial = 2,
    AnvilResult = 3,
    SmithingTableInput = 4,
    SmithingTableMaterial = 5,
    SmithingTableResult = 6,
    Armor = 7,
    LevelEntity = 8,
    BeaconPayment = 9,
    BrewingInput = 10,
    BrewingResult = 11,
    BrewingFuel = 12,
    HotbarAndInventory = 13,
    CraftingInput = 14,
    CraftingOutput = 15,
    RecipeConstruction = 16,
    RecipeNature = 17,
    RecipeItems = 18,
    RecipeSearch = 19,
    RecipeSearchBar = 20,
    RecipeEquipment = 21,
    EnchantingInput = 22,
    EnchantingMaterial = 23,
    FurnaceFuel = 24,
    FurnaceIngredient = 25,
    FurnaceResult = 26,
    HorseEquip = 27,
    Hotbar = 28,
    Inventory = 29,
    ShulkerBox = 30,
    TradeIngredient1 = 31,
    TradeIngredient2 = 32,
    TradeResult = 33,
    Offhand = 34,
    CompoundCreatorInput = 35,
    CompoundCreatorOutput = 36,
    ElementConstructorOutput = 37,
    MaterialReducerInput = 38,
    MaterialReducerOutput = 39,
    LabTableInput = 40,
    LoomInput = 41,
    LoomDye = 42,
    LoomMaterial = 43,
    LoomResult = 44,
    BlastFurnaceIngredient = 45,
    SmokerIngredient = 46,
    Trade2Ingredient1 = 47,
    Trade2Ingredient2 = 48,
    Trade2Result = 49,
    GrindstoneInput = 50,
    GrindstoneAdditional = 51,
    GrindstoneResult = 52,
    StonecutterInput = 53,
    StonecutterResult = 54,
    CartographyInput = 55,
    CartographyAdditional = 56,
    CartographyResult = 57,
    Barrel = 58,
    Cursor = 59,
    CreatedOutput = 60,
    SmithingTableTemplate = 61,
    Crafter = 62,
}

impl ContainerSlotType {
    pub fn from_id(id: u8) -> Option<Self> {
        match id {
            0 => Some(Self::Unknown),
            1 => Some(Self::AnvilInput),
            2 => Some(Self::AnvilMaterial),
            3 => Some(Self::AnvilResult),
            4 => Some(Self::SmithingTableInput),
            5 => Some(Self::SmithingTableMaterial),
            6 => Some(Self::SmithingTableResult),
            7 => Some(Self::Armor),
            8 => Some(Self::LevelEntity),
            9 => Some(Self::BeaconPayment),
            10 => Some(Self::BrewingInput),
            11 => Some(Self::BrewingResult),
            12 => Some(Self::BrewingFuel),
            13 => Some(Self::HotbarAndInventory),
            14 => Some(Self::CraftingInput),
            15 => Some(Self::CraftingOutput),
            16 => Some(Self::RecipeConstruction),
            17 => Some(Self::RecipeNature),
            18 => Some(Self::RecipeItems),
            19 => Some(Self::RecipeSearch),
            20 => Some(Self::RecipeSearchBar),
            21 => Some(Self::RecipeEquipment),
            22 => Some(Self::EnchantingInput),
            23 => Some(Self::EnchantingMaterial),
            24 => Some(Self::FurnaceFuel),
            25 => Some(Self::FurnaceIngredient),
            26 => Some(Self::FurnaceResult),
            27 => Some(Self::HorseEquip),
            28 => Some(Self::Hotbar),
            29 => Some(Self::Inventory),
            30 => Some(Self::ShulkerBox),
            31 => Some(Self::TradeIngredient1),
            32 => Some(Self::TradeIngredient2),
            33 => Some(Self::TradeResult),
            34 => Some(Self::Offhand),
            35 => Some(Self::CompoundCreatorInput),
            36 => Some(Self::CompoundCreatorOutput),
            37 => Some(Self::ElementConstructorOutput),
            38 => Some(Self::MaterialReducerInput),
            39 => Some(Self::MaterialReducerOutput),
            40 => Some(Self::LabTableInput),
            41 => Some(Self::LoomInput),
            42 => Some(Self::LoomDye),
            43 => Some(Self::LoomMaterial),
            44 => Some(Self::LoomResult),
            45 => Some(Self::BlastFurnaceIngredient),
            46 => Some(Self::SmokerIngredient),
            47 => Some(Self::Trade2Ingredient1),
            48 => Some(Self::Trade2Ingredient2),
            49 => Some(Self::Trade2Result),
            50 => Some(Self::GrindstoneInput),
            51 => Some(Self::GrindstoneAdditional),
            52 => Some(Self::GrindstoneResult),
            53 => Some(Self::StonecutterInput),
            54 => Some(Self::StonecutterResult),
            55 => Some(Self::CartographyInput),
            56 => Some(Self::CartographyAdditional),
            57 => Some(Self::CartographyResult),
            58 => Some(Self::Barrel),
            59 => Some(Self::Cursor),
            60 => Some(Self::CreatedOutput),
            61 => Some(Self::SmithingTableTemplate),
            62 => Some(Self::Crafter),
            _ => None,
        }
    }

    pub fn id(&self) -> u8 {
        *self as u8
    }
}

/// Full container name data
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/inventory/FullContainerName.java
#[derive(Debug, Clone, Default)]
pub struct FullContainerName {
    /// Container slot type
    pub container: ContainerSlotType,
    /// Optional dynamic ID (v729+)
    pub dynamic_id: Option<u32>,
}

impl FullContainerName {
    pub fn new(container: ContainerSlotType) -> Self {
        Self {
            container,
            dynamic_id: None,
        }
    }

    pub fn with_dynamic_id(container: ContainerSlotType, dynamic_id: u32) -> Self {
        Self {
            container,
            dynamic_id: Some(dynamic_id),
        }
    }

    /// Serialize the full container name (v729+ format)
    pub fn serialize(&self, buf: &mut BytesMut) {
        buf.write_u8(self.container.id());
        match self.dynamic_id {
            Some(id) => {
                buf.write_bool(true);
                buf.write_unsigned_var_int(id);
            }
            None => {
                buf.write_bool(false);
            }
        }
    }

    /// Deserialize the full container name (v729+ format)
    pub fn deserialize(buf: &mut Bytes) -> Result<Self, ProtocolError> {
        let container_id = buf.read_u8()?;
        let container = ContainerSlotType::from_id(container_id).unwrap_or_default();
        let has_dynamic_id = buf.read_bool()?;
        let dynamic_id = if has_dynamic_id {
            Some(buf.read_unsigned_var_int()?)
        } else {
            None
        };
        Ok(Self {
            container,
            dynamic_id,
        })
    }
}

/// Simplified item data for network serialization
///
/// This is a simplified version that can serialize basic items.
/// Full NBT support requires additional implementation.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/inventory/ItemData.java
#[derive(Debug, Clone, Default)]
pub struct ItemData {
    /// Item runtime ID (0 = air/empty)
    pub runtime_id: i32,
    /// Item damage/metadata value (-1 = wildcard)
    pub damage: i32,
    /// Stack count
    pub count: u8,
    /// Network ID for tracking (v407+)
    pub net_id: i32,
    /// NBT data as raw bytes (for preservation during roundtrip)
    pub nbt_data: Vec<u8>,
    /// Blocks this item can be placed on
    pub can_place: Vec<String>,
    /// Blocks this item can break
    pub can_break: Vec<String>,
    /// Block runtime ID if this item is a block
    pub block_runtime_id: i32,
    /// Blocking ticks (shield)
    pub blocking_ticks: i64,
}

impl ItemData {
    /// Create an empty/air item
    pub const AIR: ItemData = ItemData {
        runtime_id: 0,
        damage: 0,
        count: 0,
        net_id: 0,
        nbt_data: Vec::new(),
        can_place: Vec::new(),
        can_break: Vec::new(),
        block_runtime_id: 0,
        blocking_ticks: 0,
    };

    pub fn air() -> Self {
        Self::AIR.clone()
    }

    /// Check if this is an empty/air item
    pub fn is_air(&self) -> bool {
        self.runtime_id == 0
    }

    /// Create an item with basic properties
    pub fn new(runtime_id: i32, count: u8, damage: i32) -> Self {
        Self {
            runtime_id,
            damage,
            count,
            ..Default::default()
        }
    }

    /// Write item in v291 format (writeItem)
    pub fn serialize_v291(&self, buf: &mut BytesMut) {
        if self.is_air() {
            buf.write_var_int(0);
            return;
        }

        buf.write_var_int(self.runtime_id);

        // Aux value: damage << 8 | count
        let damage = if self.damage == -1 { i16::MAX as i32 } else { self.damage };
        let aux = (damage << 8) | (self.count as i32 & 0xff);
        buf.write_var_int(aux);

        // NBT size (little-endian short)
        buf.put_i16_le(self.nbt_data.len() as i16);
        if !self.nbt_data.is_empty() {
            buf.extend_from_slice(&self.nbt_data);
        }

        // Can place array
        buf.write_unsigned_var_int(self.can_place.len() as u32);
        for s in &self.can_place {
            buf.write_string(s);
        }

        // Can break array
        buf.write_unsigned_var_int(self.can_break.len() as u32);
        for s in &self.can_break {
            buf.write_string(s);
        }
    }

    /// Read item in v291 format (readItem)
    pub fn deserialize_v291(buf: &mut Bytes) -> Result<Self, ProtocolError> {
        let runtime_id = buf.read_var_int()?;
        if runtime_id == 0 {
            return Ok(Self::air());
        }

        let aux = buf.read_var_int()?;
        let damage = aux >> 8;
        let damage = if damage == i16::MAX as i32 { -1 } else { damage };
        let count = (aux & 0xff) as u8;

        // NBT size
        if buf.remaining() < 2 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let nbt_size = buf.get_i16_le() as usize;
        let nbt_data = if nbt_size > 0 {
            if buf.remaining() < nbt_size {
                return Err(ProtocolError::BufferUnderflow);
            }
            let mut data = vec![0u8; nbt_size];
            buf.copy_to_slice(&mut data);
            data
        } else {
            Vec::new()
        };

        // Can place array
        let can_place_len = buf.read_unsigned_var_int()? as usize;
        let mut can_place = Vec::with_capacity(can_place_len);
        for _ in 0..can_place_len {
            can_place.push(buf.read_string()?);
        }

        // Can break array
        let can_break_len = buf.read_unsigned_var_int()? as usize;
        let mut can_break = Vec::with_capacity(can_break_len);
        for _ in 0..can_break_len {
            can_break.push(buf.read_string()?);
        }

        Ok(Self {
            runtime_id,
            damage,
            count,
            nbt_data,
            can_place,
            can_break,
            ..Default::default()
        })
    }

    /// Write item in v407-v430 format (writeNetItem = netId + writeItem v291)
    pub fn serialize_net_item_v407(&self, buf: &mut BytesMut) {
        buf.write_var_int(self.net_id);
        self.serialize_v291(buf);
    }

    /// Read item in v407-v430 format (readNetItem = netId + readItem v291)
    pub fn deserialize_net_item_v407(buf: &mut Bytes) -> Result<Self, ProtocolError> {
        let net_id = buf.read_var_int()?;
        let mut item = Self::deserialize_v291(buf)?;
        item.net_id = net_id;
        Ok(item)
    }

    /// Write item in v431+ format (writeItem/writeNetItem unified)
    ///
    /// Ported from: org/cloudburstmc/protocol/bedrock/codec/v431/BedrockCodecHelper_v431.java#writeItem
    pub fn serialize_v431(&self, buf: &mut BytesMut) {
        if self.is_air() {
            buf.put_u8(0);
            return;
        }

        buf.write_var_int(self.runtime_id);

        // Count as unsigned short LE
        buf.put_u16_le(self.count as u16);

        // Damage as unsigned VarInt
        let damage = if self.damage == -1 { 0 } else { self.damage as u32 };
        buf.write_unsigned_var_int(damage);

        // hasNetId + netId
        let has_net_id = self.net_id != 0;
        buf.put_u8(has_net_id as u8);
        if has_net_id {
            buf.write_var_int(self.net_id);
        }

        // Block runtime ID
        buf.write_var_int(self.block_runtime_id);

        // User data (length-prefixed)
        let mut user_data = BytesMut::new();

        // NBT
        if !self.nbt_data.is_empty() {
            user_data.put_i16_le(-1);
            user_data.put_u8(1); // version byte
            user_data.extend_from_slice(&self.nbt_data);
        } else {
            user_data.put_i16_le(0);
        }

        // Can place (int32 LE count + UTF strings with short LE length prefix)
        user_data.put_i32_le(self.can_place.len() as i32);
        for s in &self.can_place {
            let bytes = s.as_bytes();
            user_data.put_u16_le(bytes.len() as u16);
            user_data.extend_from_slice(bytes);
        }

        // Can break (int32 LE count + UTF strings with short LE length prefix)
        user_data.put_i32_le(self.can_break.len() as i32);
        for s in &self.can_break {
            let bytes = s.as_bytes();
            user_data.put_u16_le(bytes.len() as u16);
            user_data.extend_from_slice(bytes);
        }

        // Blocking ticks (only for shield items - skip for now)

        // Write length-prefixed user data
        buf.write_unsigned_var_int(user_data.len() as u32);
        buf.extend_from_slice(&user_data);
    }

    /// Read item in v431+ format
    ///
    /// Ported from: org/cloudburstmc/protocol/bedrock/codec/v431/BedrockCodecHelper_v431.java#readItem
    pub fn deserialize_v431(buf: &mut Bytes) -> Result<Self, ProtocolError> {
        let runtime_id = buf.read_var_int()?;
        if runtime_id == 0 {
            return Ok(Self::air());
        }

        if buf.remaining() < 2 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let count = buf.get_u16_le() as u8;
        let damage = buf.read_unsigned_var_int()? as i32;

        let has_net_id = if buf.remaining() > 0 { buf.get_u8() != 0 } else { false };
        let net_id = if has_net_id { buf.read_var_int()? } else { 0 };

        let block_runtime_id = buf.read_var_int()?;

        // User data (length-prefixed)
        let user_data_len = buf.read_unsigned_var_int()? as usize;
        if buf.remaining() < user_data_len {
            return Err(ProtocolError::BufferUnderflow);
        }
        let mut user_data = buf.split_to(user_data_len);

        // NBT
        let nbt_data = if user_data.remaining() >= 2 {
            let nbt_marker = user_data.get_i16_le();
            if nbt_marker == -1 {
                // Has NBT: version byte + tag
                if user_data.remaining() > 0 {
                    let _version = user_data.get_u8();
                }
                // Read remaining as raw NBT (simplified)
                let data = user_data.to_vec();
                user_data.advance(user_data.remaining());
                data
            } else if nbt_marker > 0 {
                let size = nbt_marker as usize;
                if user_data.remaining() >= size {
                    let mut data = vec![0u8; size];
                    user_data.copy_to_slice(&mut data);
                    data
                } else {
                    Vec::new()
                }
            } else {
                Vec::new()
            }
        } else {
            Vec::new()
        };

        // Can place
        let can_place = if user_data.remaining() >= 4 {
            let len = user_data.get_i32_le() as usize;
            let mut items = Vec::with_capacity(len.min(64));
            for _ in 0..len {
                if user_data.remaining() < 2 { break; }
                let str_len = user_data.get_u16_le() as usize;
                if user_data.remaining() < str_len { break; }
                let mut str_bytes = vec![0u8; str_len];
                user_data.copy_to_slice(&mut str_bytes);
                items.push(String::from_utf8_lossy(&str_bytes).into_owned());
            }
            items
        } else {
            Vec::new()
        };

        // Can break
        let can_break = if user_data.remaining() >= 4 {
            let len = user_data.get_i32_le() as usize;
            let mut items = Vec::with_capacity(len.min(64));
            for _ in 0..len {
                if user_data.remaining() < 2 { break; }
                let str_len = user_data.get_u16_le() as usize;
                if user_data.remaining() < str_len { break; }
                let mut str_bytes = vec![0u8; str_len];
                user_data.copy_to_slice(&mut str_bytes);
                items.push(String::from_utf8_lossy(&str_bytes).into_owned());
            }
            items
        } else {
            Vec::new()
        };

        Ok(Self {
            runtime_id,
            damage,
            count,
            net_id,
            nbt_data,
            can_place,
            can_break,
            block_runtime_id,
            blocking_ticks: 0,
        })
    }

    /// Write item in v431+ format (writeNetItem = writeItem in v431+)
    pub fn serialize_net_item(&self, buf: &mut BytesMut) {
        self.serialize_v431(buf);
    }

    /// Read item in v431+ format (readNetItem = readItem in v431+)
    pub fn deserialize_net_item(buf: &mut Bytes) -> Result<Self, ProtocolError> {
        Self::deserialize_v431(buf)
    }

    /// Write item in "ItemInstance" format (`writeItemInstance`), used for items embedded
    /// inside other packets (e.g. `CreativeContentPacket`'s groups/contents, crafting recipe
    /// results). This is a **different wire format from `writeItem`/`writeNetItem`**
    /// (`serialize_v431` above): same layout, but with the `hasNetId`/`netId` fields removed.
    ///
    /// `BedrockCodecHelper#writeItemInstance` is only overridden 3 times across all of
    /// CloudburstMC/Protocol's version history: v291 (identical to `writeItem` at that version -
    /// use [`Self::serialize_v291`] directly), v431 (this function - stable through v2167), and
    /// v2168 (wire format changes again - see [`Self::serialize_item_instance_v2168`]).
    ///
    /// Ported from: org/cloudburstmc/protocol/bedrock/codec/v431/BedrockCodecHelper_v431.java#writeItemInstance
    /// Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/codec/v431/BedrockCodecHelper_v431.java
    pub fn serialize_item_instance_v431(&self, buf: &mut BytesMut) {
        if self.is_air() {
            buf.put_u8(0);
            return;
        }

        buf.write_var_int(self.runtime_id);

        // Count as unsigned short LE, damage as unsigned VarInt (same as serialize_v431)
        buf.put_u16_le(self.count as u16);
        let damage = if self.damage == -1 { 0 } else { self.damage as u32 };
        buf.write_unsigned_var_int(damage);

        // No hasNetId/netId fields here - this is the field that's missing from writeItem.

        // Block runtime ID
        buf.write_var_int(self.block_runtime_id);

        let user_data = Self::write_item_instance_user_data(self.nbt_data.as_slice(), &self.can_place, &self.can_break);
        buf.write_unsigned_var_int(user_data.len() as u32);
        buf.extend_from_slice(&user_data);

        // Blocking ticks (shield items only): matches serialize_v431's same intentional gap -
        // this crate has no shield-item identifier lookup wired to ItemData yet.
    }

    /// Read item in "ItemInstance" format (`readItemInstance`), the counterpart to
    /// [`Self::serialize_item_instance_v431`]. Stable for v431..v2167.
    ///
    /// Ported from: org/cloudburstmc/protocol/bedrock/codec/v431/BedrockCodecHelper_v431.java#readItemInstance
    pub fn deserialize_item_instance_v431(buf: &mut Bytes) -> Result<Self, ProtocolError> {
        let runtime_id = buf.read_var_int()?;
        if runtime_id == 0 {
            return Ok(Self::air());
        }

        if buf.remaining() < 2 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let count = buf.get_u16_le() as u8;
        let damage = buf.read_unsigned_var_int()? as i32;

        // No hasNetId/netId fields here - readItemInstance never reads them.

        let block_runtime_id = buf.read_var_int()?;

        let user_data_len = buf.read_unsigned_var_int()? as usize;
        if buf.remaining() < user_data_len {
            return Err(ProtocolError::BufferUnderflow);
        }
        let mut user_data = buf.split_to(user_data_len);
        let (nbt_data, can_place, can_break) = Self::read_item_instance_user_data(&mut user_data);

        Ok(Self {
            runtime_id,
            damage,
            count,
            net_id: 0,
            nbt_data,
            can_place,
            can_break,
            block_runtime_id,
            blocking_ticks: 0,
        })
    }

    /// Write item in "ItemInstance" format for v2168+ (`NetworkItemInstanceDescriptorData`).
    /// Wire format changed from [`Self::serialize_item_instance_v431`]: count/damage/
    /// blockRuntimeId/userDataLen are now written unconditionally, even for air (no more
    /// "single zero byte" shortcut for air items).
    ///
    /// Ported from: org/cloudburstmc/protocol/bedrock/codec/v2168/BedrockCodecHelper_v2168.java#writeItemInstance
    /// Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/codec/v2168/BedrockCodecHelper_v2168.java
    pub fn serialize_item_instance_v2168(&self, buf: &mut BytesMut) {
        let air = self.is_air();

        buf.write_var_int(if air { 0 } else { self.runtime_id });
        buf.put_u16_le(self.count as u16);
        let damage = if self.damage == -1 { 0 } else { self.damage as u32 };
        buf.write_unsigned_var_int(damage);
        buf.write_var_int(if air { 0 } else { self.block_runtime_id });

        if air {
            // Java writes an explicit zero-length user data blob for air, rather than
            // stopping early like v431's writeItemInstance did.
            buf.write_unsigned_var_int(0);
            return;
        }

        let user_data = Self::write_item_instance_user_data(self.nbt_data.as_slice(), &self.can_place, &self.can_break);
        buf.write_unsigned_var_int(user_data.len() as u32);
        buf.extend_from_slice(&user_data);
    }

    /// Read item in "ItemInstance" format for v2168+, the counterpart to
    /// [`Self::serialize_item_instance_v2168`].
    ///
    /// Ported from: org/cloudburstmc/protocol/bedrock/codec/v2168/BedrockCodecHelper_v2168.java#readItemInstance
    pub fn deserialize_item_instance_v2168(buf: &mut Bytes) -> Result<Self, ProtocolError> {
        let runtime_id = buf.read_var_int()?;

        if buf.remaining() < 2 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let count = buf.get_u16_le() as u8;
        let damage = buf.read_unsigned_var_int()? as i32;
        let block_runtime_id = buf.read_var_int()?;

        let user_data_len = buf.read_unsigned_var_int()? as usize;
        if buf.remaining() < user_data_len {
            return Err(ProtocolError::BufferUnderflow);
        }
        let mut user_data = buf.split_to(user_data_len);

        if user_data.is_empty() {
            // Matches Java's `if (buf.isReadable())` guard - air items (and any item with an
            // explicitly empty user data blob) skip NBT/canPlace/canBreak/blockingTicks parsing.
            return Ok(Self {
                runtime_id,
                damage,
                count,
                block_runtime_id,
                ..Default::default()
            });
        }

        let (nbt_data, can_place, can_break) = Self::read_item_instance_user_data(&mut user_data);

        Ok(Self {
            runtime_id,
            damage,
            count,
            net_id: 0,
            nbt_data,
            can_place,
            can_break,
            block_runtime_id,
            blocking_ticks: 0,
        })
    }

    /// Shared user-data blob writer for the `writeItemInstance` family (v431 and v2168 both use
    /// this exact NBT/canPlace/canBreak encoding - only the surrounding fields differ).
    fn write_item_instance_user_data(nbt_data: &[u8], can_place: &[String], can_break: &[String]) -> BytesMut {
        let mut user_data = BytesMut::new();

        if !nbt_data.is_empty() {
            user_data.put_i16_le(-1);
            user_data.put_u8(1); // NBT version byte, hardcoded in the current Bedrock protocol
            user_data.extend_from_slice(nbt_data);
        } else {
            user_data.put_i16_le(0);
        }

        user_data.put_i32_le(can_place.len() as i32);
        for s in can_place {
            let bytes = s.as_bytes();
            user_data.put_u16_le(bytes.len() as u16);
            user_data.extend_from_slice(bytes);
        }

        user_data.put_i32_le(can_break.len() as i32);
        for s in can_break {
            let bytes = s.as_bytes();
            user_data.put_u16_le(bytes.len() as u16);
            user_data.extend_from_slice(bytes);
        }

        user_data
    }

    /// Shared user-data blob reader for the `readItemInstance` family. Mirrors
    /// [`Self::write_item_instance_user_data`].
    fn read_item_instance_user_data(user_data: &mut Bytes) -> (Vec<u8>, Vec<String>, Vec<String>) {
        let nbt_data = if user_data.remaining() >= 2 {
            let nbt_marker = user_data.get_i16_le();
            if nbt_marker == -1 {
                if user_data.remaining() > 0 {
                    let _version = user_data.get_u8();
                }
                let data = user_data.to_vec();
                user_data.advance(user_data.remaining());
                data
            } else if nbt_marker > 0 {
                let size = nbt_marker as usize;
                if user_data.remaining() >= size {
                    let mut data = vec![0u8; size];
                    user_data.copy_to_slice(&mut data);
                    data
                } else {
                    Vec::new()
                }
            } else {
                Vec::new()
            }
        } else {
            Vec::new()
        };

        let can_place = if user_data.remaining() >= 4 {
            let len = user_data.get_i32_le() as usize;
            let mut items = Vec::with_capacity(len.min(64));
            for _ in 0..len {
                if user_data.remaining() < 2 { break; }
                let str_len = user_data.get_u16_le() as usize;
                if user_data.remaining() < str_len { break; }
                let mut str_bytes = vec![0u8; str_len];
                user_data.copy_to_slice(&mut str_bytes);
                items.push(String::from_utf8_lossy(&str_bytes).into_owned());
            }
            items
        } else {
            Vec::new()
        };

        let can_break = if user_data.remaining() >= 4 {
            let len = user_data.get_i32_le() as usize;
            let mut items = Vec::with_capacity(len.min(64));
            for _ in 0..len {
                if user_data.remaining() < 2 { break; }
                let str_len = user_data.get_u16_le() as usize;
                if user_data.remaining() < str_len { break; }
                let mut str_bytes = vec![0u8; str_len];
                user_data.copy_to_slice(&mut str_bytes);
                items.push(String::from_utf8_lossy(&str_bytes).into_owned());
            }
            items
        } else {
            Vec::new()
        };

        (nbt_data, can_place, can_break)
    }

    /// Write an item in the `writeItemInstance` wire format for the given protocol version,
    /// dispatching to the correct version tier. Use this (not `serialize_v291`/`serialize_v431`)
    /// for any field that Java serializes via `BedrockCodecHelper#writeItemInstance` (creative
    /// content items/group icons, crafting recipe results, etc) - `writeItemInstance` is a
    /// different method from `writeItem`/`writeNetItem` and has its own version boundaries.
    ///
    /// Boundaries (matching `writeItemInstance`'s actual override points in
    /// CloudburstMC/Protocol): v291 == writeItem at that version, v431 introduces the split from
    /// writeItem (drops hasNetId/netId), v2168 restructures the format again.
    pub fn serialize_item_instance(&self, buf: &mut BytesMut, version: i32) {
        if version >= 2168 {
            self.serialize_item_instance_v2168(buf);
        } else if version >= 431 {
            self.serialize_item_instance_v431(buf);
        } else {
            self.serialize_v291(buf);
        }
    }

    /// Read an item in the `readItemInstance` wire format for the given protocol version. See
    /// [`Self::serialize_item_instance`].
    pub fn deserialize_item_instance(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        if version >= 2168 {
            Self::deserialize_item_instance_v2168(buf)
        } else if version >= 431 {
            Self::deserialize_item_instance_v431(buf)
        } else {
            Self::deserialize_v291(buf)
        }
    }
}

/// Packet ID: 49
///
/// Sent to update the contents of an inventory/container.
///
/// ## Version History
/// - v291: containerId + items (writeItem format)
/// - v407: containerId + items (writeNetItem format - adds netId)
/// - v712: adds dynamicId at end
/// - v729: adds full containerNameData + dynamicContainerSize
/// - v748: replaces dynamicContainerSize with storageItem
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/InventoryContentPacket.java
#[derive(Debug, Clone, Default)]
pub struct InventoryContentPacket {
    /// Container/inventory ID
    pub container_id: u32,

    /// Inventory contents
    pub contents: Vec<ItemData>,

    /// Container name data (v712+)
    /// v712: Just stores dynamicId
    /// v729+: Full containerNameData
    pub container_name_data: Option<FullContainerName>,

    /// Dynamic container size (v729-v747)
    /// Deprecated in v748 - use storage_item size instead
    pub dynamic_container_size: u32,

    /// Storage item (v748+)
    /// Used instead of dynamic_container_size
    pub storage_item: Option<ItemData>,
}

impl InventoryContentPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 49;

    /// Create a new InventoryContentPacket
    pub fn new(container_id: u32) -> Self {
        Self {
            container_id,
            contents: Vec::new(),
            container_name_data: None,
            dynamic_container_size: 0,
            storage_item: None,
        }
    }

    /// Create with contents
    pub fn with_contents(container_id: u32, contents: Vec<ItemData>) -> Self {
        Self {
            container_id,
            contents,
            container_name_data: None,
            dynamic_container_size: 0,
            storage_item: None,
        }
    }
}

impl BedrockPacket for InventoryContentPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::InventoryContent
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl VersionedPacket for InventoryContentPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        // Container ID
        buf.write_unsigned_var_int(self.container_id);

        // Contents array
        buf.write_unsigned_var_int(self.contents.len() as u32);
        for item in &self.contents {
            if version >= 431 {
                item.serialize_v431(buf);
            } else if version >= 407 {
                item.serialize_net_item_v407(buf);
            } else {
                item.serialize_v291(buf);
            }
        }

        // v712-v728: Just dynamic ID
        if (712..729).contains(&version) {
            let dynamic_id = self.container_name_data
                .as_ref()
                .and_then(|c| c.dynamic_id)
                .unwrap_or(0);
            buf.write_unsigned_var_int(dynamic_id);
        }

        // v729+: Full container name data + dynamic size or storage item
        if version >= 729 {
            if let Some(ref container_name) = self.container_name_data {
                container_name.serialize(buf);
            } else {
                // Default container name
                FullContainerName::default().serialize(buf);
            }

            if version >= 748 {
                // v748+: Storage item
                if let Some(ref storage) = self.storage_item {
                    storage.serialize_net_item(buf);
                } else {
                    ItemData::air().serialize_net_item(buf);
                }
            } else {
                // v729-747: Dynamic container size
                buf.write_unsigned_var_int(self.dynamic_container_size);
            }
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        // Container ID
        let container_id = buf.read_unsigned_var_int()?;

        // Contents array
        let count = buf.read_unsigned_var_int()? as usize;
        let mut contents = Vec::with_capacity(count);
        for _ in 0..count {
            let item = if version >= 431 {
                ItemData::deserialize_v431(buf)?
            } else if version >= 407 {
                ItemData::deserialize_net_item_v407(buf)?
            } else {
                ItemData::deserialize_v291(buf)?
            };
            contents.push(item);
        }

        let mut container_name_data = None;
        let mut dynamic_container_size = 0;
        let mut storage_item = None;

        // v712-v728: Just dynamic ID
        if (712..729).contains(&version) {
            let dynamic_id = buf.read_unsigned_var_int()?;
            container_name_data = Some(FullContainerName {
                container: ContainerSlotType::Unknown,
                dynamic_id: if dynamic_id == 0 { None } else { Some(dynamic_id) },
            });
        }

        // v729+: Full container name data
        if version >= 729 {
            container_name_data = Some(FullContainerName::deserialize(buf)?);

            if version >= 748 {
                // v748+: Storage item
                storage_item = Some(ItemData::deserialize_net_item(buf)?);
            } else {
                // v729-747: Dynamic container size
                dynamic_container_size = buf.read_unsigned_var_int()?;
            }
        }

        Ok(Self {
            container_id,
            contents,
            container_name_data,
            dynamic_container_size,
            storage_item,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_item_data_air() {
        let item = ItemData::air();
        assert!(item.is_air());
        assert_eq!(item.runtime_id, 0);
    }

    #[test]
    fn test_item_data_roundtrip_v291() {
        let original = ItemData::new(100, 64, 0);

        let mut buf = BytesMut::new();
        original.serialize_v291(&mut buf);

        let mut read_buf = buf.freeze();
        let decoded = ItemData::deserialize_v291(&mut read_buf).unwrap();

        assert_eq!(decoded.runtime_id, 100);
        assert_eq!(decoded.count, 64);
        assert_eq!(decoded.damage, 0);
    }

    #[test]
    fn test_item_data_roundtrip_net_item() {
        let mut original = ItemData::new(200, 32, 5);
        original.net_id = 12345;

        let mut buf = BytesMut::new();
        original.serialize_net_item(&mut buf);

        let mut read_buf = buf.freeze();
        let decoded = ItemData::deserialize_net_item(&mut read_buf).unwrap();

        assert_eq!(decoded.runtime_id, 200);
        assert_eq!(decoded.count, 32);
        assert_eq!(decoded.damage, 5);
        assert_eq!(decoded.net_id, 12345);
    }

    #[test]
    fn test_item_instance_v431_roundtrip() {
        let mut original = ItemData::new(100, 64, 5);
        original.can_place = vec!["minecraft:stone".to_string()];
        original.can_break = vec!["minecraft:dirt".to_string(), "minecraft:grass".to_string()];
        original.block_runtime_id = 7;

        let mut buf = BytesMut::new();
        original.serialize_item_instance_v431(&mut buf);

        let mut read_buf = buf.freeze();
        let decoded = ItemData::deserialize_item_instance_v431(&mut read_buf).unwrap();

        assert_eq!(decoded.runtime_id, 100);
        assert_eq!(decoded.count, 64);
        assert_eq!(decoded.damage, 5);
        assert_eq!(decoded.block_runtime_id, 7);
        assert_eq!(decoded.can_place, vec!["minecraft:stone".to_string()]);
        assert_eq!(
            decoded.can_break,
            vec!["minecraft:dirt".to_string(), "minecraft:grass".to_string()]
        );
        // writeItemInstance never has a netId field - decoded should always be 0 regardless of
        // what was set on the source item.
        assert_eq!(decoded.net_id, 0);
    }

    #[test]
    fn test_item_instance_v431_omits_net_id_on_wire() {
        // This is the actual regression this format split fixes: serialize_v431 (writeItem)
        // writes a hasNetId byte + optional netId varint that writeItemInstance never writes.
        // Prove the two wire outputs diverge exactly there when net_id is set.
        let mut item = ItemData::new(100, 64, 0);
        item.net_id = 42;

        let mut instance_buf = BytesMut::new();
        item.serialize_item_instance_v431(&mut instance_buf);

        let mut net_item_buf = BytesMut::new();
        item.serialize_v431(&mut net_item_buf);

        assert_ne!(
            instance_buf.len(),
            net_item_buf.len(),
            "writeItemInstance and writeItem must diverge once a netId is present"
        );
        // writeItem's extra bytes vs writeItemInstance are exactly: 1 byte hasNetId=true + the
        // netId VarInt (1 byte for 42).
        assert_eq!(net_item_buf.len(), instance_buf.len() + 2);
    }

    #[test]
    fn test_item_instance_v431_air() {
        let air = ItemData::air();

        let mut buf = BytesMut::new();
        air.serialize_item_instance_v431(&mut buf);

        // v431's writeItemInstance writes a single zero byte for air and nothing else.
        assert_eq!(&buf[..], &[0u8]);

        let mut read_buf = buf.freeze();
        let decoded = ItemData::deserialize_item_instance_v431(&mut read_buf).unwrap();
        assert!(decoded.is_air());
    }

    #[test]
    fn test_item_instance_v2168_roundtrip() {
        let mut original = ItemData::new(300, 16, 2);
        original.can_place = vec!["minecraft:sand".to_string()];
        original.block_runtime_id = 9;

        let mut buf = BytesMut::new();
        original.serialize_item_instance_v2168(&mut buf);

        let mut read_buf = buf.freeze();
        let decoded = ItemData::deserialize_item_instance_v2168(&mut read_buf).unwrap();

        assert_eq!(decoded.runtime_id, 300);
        assert_eq!(decoded.count, 16);
        assert_eq!(decoded.damage, 2);
        assert_eq!(decoded.block_runtime_id, 9);
        assert_eq!(decoded.can_place, vec!["minecraft:sand".to_string()]);
        assert_eq!(decoded.net_id, 0);
    }

    #[test]
    fn test_item_instance_v2168_air_writes_full_fields() {
        // Unlike v431, v2168's writeItemInstance always writes count/damage/blockRuntimeId/
        // userDataLen even for air - no more "single zero byte" shortcut.
        let air = ItemData::air();

        let mut buf = BytesMut::new();
        air.serialize_item_instance_v2168(&mut buf);

        assert!(
            buf.len() > 1,
            "v2168 writeItemInstance must write more than a single byte for air, got {} bytes",
            buf.len()
        );

        let mut read_buf = buf.freeze();
        let decoded = ItemData::deserialize_item_instance_v2168(&mut read_buf).unwrap();
        assert!(decoded.is_air());
        assert_eq!(decoded.block_runtime_id, 0);
    }

    #[test]
    fn test_item_instance_dispatch_by_version() {
        let mut item = ItemData::new(100, 1, 0);
        item.net_id = 99; // must never appear on the wire for any of these tiers

        for version in [291, 407, 430, 431, 776, 924, 2167, 2168, 3000] {
            let mut buf = BytesMut::new();
            item.serialize_item_instance(&mut buf, version);

            let mut read_buf = buf.freeze();
            let decoded = ItemData::deserialize_item_instance(&mut read_buf, version)
                .unwrap_or_else(|e| panic!("round-trip failed at version {version}: {e:?}"));

            assert_eq!(decoded.runtime_id, 100, "version {version}");
            assert_eq!(decoded.net_id, 0, "version {version} leaked a netId");
        }
    }

    #[test]
    fn test_roundtrip_v291() {
        let packet = InventoryContentPacket::with_contents(
            1,
            vec![
                ItemData::new(100, 64, 0),
                ItemData::air(),
                ItemData::new(200, 1, -1),
            ],
        );

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = InventoryContentPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.container_id, 1);
        assert_eq!(decoded.contents.len(), 3);
        assert_eq!(decoded.contents[0].runtime_id, 100);
        assert!(decoded.contents[1].is_air());
        assert_eq!(decoded.contents[2].damage, -1);
    }

    #[test]
    fn test_roundtrip_v407() {
        let mut contents = vec![ItemData::new(100, 64, 0)];
        contents[0].net_id = 999;

        let packet = InventoryContentPacket::with_contents(5, contents);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 407).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = InventoryContentPacket::deserialize(&mut read_buf, 407).unwrap();

        assert_eq!(decoded.container_id, 5);
        assert_eq!(decoded.contents[0].net_id, 999);
    }

    #[test]
    fn test_roundtrip_v729() {
        let mut packet = InventoryContentPacket::new(10);
        packet.contents.push(ItemData::new(50, 10, 0));
        packet.container_name_data = Some(FullContainerName::with_dynamic_id(
            ContainerSlotType::Inventory,
            42,
        ));
        packet.dynamic_container_size = 27;

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 729).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = InventoryContentPacket::deserialize(&mut read_buf, 729).unwrap();

        assert_eq!(decoded.container_id, 10);
        assert_eq!(decoded.dynamic_container_size, 27);
        let container_name = decoded.container_name_data.unwrap();
        assert_eq!(container_name.container, ContainerSlotType::Inventory);
        assert_eq!(container_name.dynamic_id, Some(42));
    }

    #[test]
    fn test_roundtrip_v748() {
        let mut packet = InventoryContentPacket::new(15);
        packet.contents.push(ItemData::new(100, 1, 0));
        packet.container_name_data = Some(FullContainerName::new(ContainerSlotType::Hotbar));
        packet.storage_item = Some(ItemData::new(200, 5, 0));

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 748).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = InventoryContentPacket::deserialize(&mut read_buf, 748).unwrap();

        assert_eq!(decoded.container_id, 15);
        assert!(decoded.storage_item.is_some());
        let storage = decoded.storage_item.unwrap();
        assert_eq!(storage.runtime_id, 200);
    }

    #[test]
    fn test_container_slot_type() {
        assert_eq!(ContainerSlotType::Inventory.id(), 29);
        assert_eq!(ContainerSlotType::from_id(29), Some(ContainerSlotType::Inventory));
        assert_eq!(ContainerSlotType::from_id(255), None);
    }
}
