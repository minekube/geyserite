//! Camera aim assist presets packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/CameraAimAssistPresetsPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/CameraAimAssistPresetsPacket.java
//!
//! Serializers: v766, v776, v800, v898
//!
//! Packet ID: 320 (since v766)
//!
//! Tier 2 packet: Many version-specific fields and structural changes.
//!
//! Version History:
//! - v766: Initial version with categories (wrapped), presets, item settings
//! - v776: Adds operation field, removes categories string from preset, changes preset structure
//! - v800: Changes categories from CameraAimAssistCategories to direct CameraAimAssistCategory list (categoryDefinitions)
//! - v898: Category adds blockTagPriorities; preset changes exclusionList to blockExclusionList, entityExclusionList, blockTagExclusionList

use bytes::{Buf, BufMut, Bytes, BytesMut};

use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Camera aim assist operation type (v776+)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum CameraAimAssistOperation {
    #[default]
    Set = 0,
    AddToExisting = 1,
}

impl CameraAimAssistOperation {
    pub fn from_ordinal(ordinal: u8) -> Self {
        match ordinal {
            0 => Self::Set,
            1 => Self::AddToExisting,
            _ => Self::Set,
        }
    }

    pub fn ordinal(&self) -> u8 {
        *self as u8
    }
}

/// Priority entry for entity/block targeting
#[derive(Debug, Clone, Default)]
pub struct CameraAimAssistPriority {
    pub name: String,
    pub priority: i32,
}

impl CameraAimAssistPriority {
    pub fn new(name: impl Into<String>, priority: i32) -> Self {
        Self {
            name: name.into(),
            priority,
        }
    }
}

/// Item settings for aim assist
#[derive(Debug, Clone, Default)]
pub struct CameraAimAssistItemSettings {
    pub item_id: String,
    pub category: String,
}

impl CameraAimAssistItemSettings {
    pub fn new(item_id: impl Into<String>, category: impl Into<String>) -> Self {
        Self {
            item_id: item_id.into(),
            category: category.into(),
        }
    }
}

/// Category definition for aim assist
#[derive(Debug, Clone, Default)]
pub struct CameraAimAssistCategory {
    pub name: String,
    pub entity_priorities: Vec<CameraAimAssistPriority>,
    pub block_priorities: Vec<CameraAimAssistPriority>,
    /// Block tag priorities (v898+)
    pub block_tag_priorities: Vec<CameraAimAssistPriority>,
    pub entity_default_priorities: Option<i32>,
    pub block_default_priorities: Option<i32>,
}

/// Categories wrapper (v766 only, deprecated in v800)
#[derive(Debug, Clone, Default)]
pub struct CameraAimAssistCategories {
    pub identifier: String,
    pub categories: Vec<CameraAimAssistCategory>,
}

/// Preset definition for aim assist
#[derive(Debug, Clone, Default)]
pub struct CameraAimAssistPresetDefinition {
    pub identifier: String,
    /// Categories string (v766 only, deprecated in v776)
    pub categories: String,
    /// Single exclusion list (v766-v776, deprecated in v898)
    pub exclusion_list: Vec<String>,
    /// Block exclusion list (v898+)
    pub block_exclusion_list: Vec<String>,
    /// Entity exclusion list (v898+)
    pub entity_exclusion_list: Vec<String>,
    /// Block tag exclusion list (v898+)
    pub block_tag_exclusion_list: Vec<String>,
    pub liquid_targeting_list: Vec<String>,
    pub item_settings: Vec<CameraAimAssistItemSettings>,
    pub default_item_settings: Option<String>,
    pub hand_settings: Option<String>,
}

/// Packet ID: 320
///
/// Sent to define camera aim assist presets and categories.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/CameraAimAssistPresetsPacket.java
#[derive(Debug, Clone, Default)]
pub struct CameraAimAssistPresetsPacket {
    /// Categories wrapped (v766 only, deprecated in v800)
    pub categories: Vec<CameraAimAssistCategories>,
    /// Category definitions (v800+)
    pub category_definitions: Vec<CameraAimAssistCategory>,
    /// Preset definitions
    pub presets: Vec<CameraAimAssistPresetDefinition>,
    /// Operation type (v776+)
    pub operation: CameraAimAssistOperation,
}

impl CameraAimAssistPresetsPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 320;

    /// Create a new empty CameraAimAssistPresetsPacket
    pub fn new() -> Self {
        Self::default()
    }
}

impl BedrockPacket for CameraAimAssistPresetsPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::Unknown // CameraAimAssistPresets not in enum yet
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl VersionedPacket for CameraAimAssistPresetsPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        if version < 800 {
            // v766-v776: Write categories wrapped format
            buf.write_unsigned_var_int(self.categories.len() as u32);
            for cat_wrapper in &self.categories {
                write_categories_wrapper(buf, cat_wrapper, version)?;
            }
        } else {
            // v800+: Write direct category definitions
            buf.write_unsigned_var_int(self.category_definitions.len() as u32);
            for category in &self.category_definitions {
                write_category(buf, category, version)?;
            }
        }

        // Write presets
        buf.write_unsigned_var_int(self.presets.len() as u32);
        for preset in &self.presets {
            write_preset(buf, preset, version)?;
        }

        // v776+: Write operation
        if version >= 776 {
            buf.put_u8(self.operation.ordinal());
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let mut packet = Self::default();

        if version < 800 {
            // v766-v776: Read categories wrapped format
            let count = buf.read_unsigned_var_int()? as usize;
            packet.categories.reserve(count);
            for _ in 0..count {
                packet
                    .categories
                    .push(read_categories_wrapper(buf, version)?);
            }
        } else {
            // v800+: Read direct category definitions
            let count = buf.read_unsigned_var_int()? as usize;
            packet.category_definitions.reserve(count);
            for _ in 0..count {
                packet
                    .category_definitions
                    .push(read_category(buf, version)?);
            }
        }

        // Read presets
        let preset_count = buf.read_unsigned_var_int()? as usize;
        packet.presets.reserve(preset_count);
        for _ in 0..preset_count {
            packet.presets.push(read_preset(buf, version)?);
        }

        // v776+: Read operation
        if version >= 776 {
            if buf.remaining() < 1 {
                return Err(ProtocolError::BufferUnderflow);
            }
            packet.operation = CameraAimAssistOperation::from_ordinal(buf.get_u8());
        }

        Ok(packet)
    }
}

// Helper functions

fn write_categories_wrapper(
    buf: &mut BytesMut,
    wrapper: &CameraAimAssistCategories,
    version: i32,
) -> Result<(), ProtocolError> {
    buf.write_string(&wrapper.identifier);
    buf.write_unsigned_var_int(wrapper.categories.len() as u32);
    for category in &wrapper.categories {
        write_category(buf, category, version)?;
    }
    Ok(())
}

fn read_categories_wrapper(
    buf: &mut Bytes,
    version: i32,
) -> Result<CameraAimAssistCategories, ProtocolError> {
    let identifier = buf.read_string()?;
    let count = buf.read_unsigned_var_int()? as usize;
    let mut categories = Vec::with_capacity(count);
    for _ in 0..count {
        categories.push(read_category(buf, version)?);
    }
    Ok(CameraAimAssistCategories {
        identifier,
        categories,
    })
}

fn write_category(
    buf: &mut BytesMut,
    category: &CameraAimAssistCategory,
    version: i32,
) -> Result<(), ProtocolError> {
    buf.write_string(&category.name);

    // Entity priorities
    buf.write_unsigned_var_int(category.entity_priorities.len() as u32);
    for priority in &category.entity_priorities {
        write_priority(buf, priority)?;
    }

    // Block priorities
    buf.write_unsigned_var_int(category.block_priorities.len() as u32);
    for priority in &category.block_priorities {
        write_priority(buf, priority)?;
    }

    // v898+: Block tag priorities
    if version >= 898 {
        buf.write_unsigned_var_int(category.block_tag_priorities.len() as u32);
        for priority in &category.block_tag_priorities {
            write_priority(buf, priority)?;
        }
    }

    // Optional default priorities
    write_optional_i32_le(buf, category.entity_default_priorities);
    write_optional_i32_le(buf, category.block_default_priorities);

    Ok(())
}

fn read_category(buf: &mut Bytes, version: i32) -> Result<CameraAimAssistCategory, ProtocolError> {
    let name = buf.read_string()?;

    // Entity priorities
    let entity_count = buf.read_unsigned_var_int()? as usize;
    let mut entity_priorities = Vec::with_capacity(entity_count);
    for _ in 0..entity_count {
        entity_priorities.push(read_priority(buf)?);
    }

    // Block priorities
    let block_count = buf.read_unsigned_var_int()? as usize;
    let mut block_priorities = Vec::with_capacity(block_count);
    for _ in 0..block_count {
        block_priorities.push(read_priority(buf)?);
    }

    // v898+: Block tag priorities
    let block_tag_priorities = if version >= 898 {
        let count = buf.read_unsigned_var_int()? as usize;
        let mut vec = Vec::with_capacity(count);
        for _ in 0..count {
            vec.push(read_priority(buf)?);
        }
        vec
    } else {
        Vec::new()
    };

    // Optional default priorities
    let entity_default_priorities = read_optional_i32_le(buf)?;
    let block_default_priorities = read_optional_i32_le(buf)?;

    Ok(CameraAimAssistCategory {
        name,
        entity_priorities,
        block_priorities,
        block_tag_priorities,
        entity_default_priorities,
        block_default_priorities,
    })
}

fn write_preset(
    buf: &mut BytesMut,
    preset: &CameraAimAssistPresetDefinition,
    version: i32,
) -> Result<(), ProtocolError> {
    buf.write_string(&preset.identifier);

    // v766 only: categories string
    if version < 776 {
        buf.write_string(&preset.categories);
    }

    if version >= 898 {
        // v898+: Separate exclusion lists
        write_string_array(buf, &preset.block_exclusion_list)?;
        write_string_array(buf, &preset.entity_exclusion_list)?;
        write_string_array(buf, &preset.block_tag_exclusion_list)?;
    } else {
        // v766-v776: Single exclusion list
        write_string_array(buf, &preset.exclusion_list)?;
    }

    // Common fields
    write_string_array(buf, &preset.liquid_targeting_list)?;

    // Item settings
    buf.write_unsigned_var_int(preset.item_settings.len() as u32);
    for item_setting in &preset.item_settings {
        write_item_setting(buf, item_setting)?;
    }

    // Optional strings
    write_optional_string(buf, &preset.default_item_settings);
    write_optional_string(buf, &preset.hand_settings);

    Ok(())
}

fn read_preset(
    buf: &mut Bytes,
    version: i32,
) -> Result<CameraAimAssistPresetDefinition, ProtocolError> {
    let identifier = buf.read_string()?;

    // v766 only: categories string
    let categories = if version < 776 {
        buf.read_string()?
    } else {
        String::new()
    };

    let (exclusion_list, block_exclusion_list, entity_exclusion_list, block_tag_exclusion_list) =
        if version >= 898 {
            // v898+: Separate exclusion lists
            let block = read_string_array(buf)?;
            let entity = read_string_array(buf)?;
            let block_tag = read_string_array(buf)?;
            (Vec::new(), block, entity, block_tag)
        } else {
            // v766-v776: Single exclusion list
            let list = read_string_array(buf)?;
            (list, Vec::new(), Vec::new(), Vec::new())
        };

    // Common fields
    let liquid_targeting_list = read_string_array(buf)?;

    // Item settings
    let item_count = buf.read_unsigned_var_int()? as usize;
    let mut item_settings = Vec::with_capacity(item_count);
    for _ in 0..item_count {
        item_settings.push(read_item_setting(buf)?);
    }

    // Optional strings
    let default_item_settings = read_optional_string(buf)?;
    let hand_settings = read_optional_string(buf)?;

    Ok(CameraAimAssistPresetDefinition {
        identifier,
        categories,
        exclusion_list,
        block_exclusion_list,
        entity_exclusion_list,
        block_tag_exclusion_list,
        liquid_targeting_list,
        item_settings,
        default_item_settings,
        hand_settings,
    })
}

fn write_priority(
    buf: &mut BytesMut,
    priority: &CameraAimAssistPriority,
) -> Result<(), ProtocolError> {
    buf.write_string(&priority.name);
    buf.put_i32_le(priority.priority);
    Ok(())
}

fn read_priority(buf: &mut Bytes) -> Result<CameraAimAssistPriority, ProtocolError> {
    let name = buf.read_string()?;
    if buf.remaining() < 4 {
        return Err(ProtocolError::BufferUnderflow);
    }
    let priority = buf.get_i32_le();
    Ok(CameraAimAssistPriority { name, priority })
}

fn write_item_setting(
    buf: &mut BytesMut,
    setting: &CameraAimAssistItemSettings,
) -> Result<(), ProtocolError> {
    buf.write_string(&setting.item_id);
    buf.write_string(&setting.category);
    Ok(())
}

fn read_item_setting(buf: &mut Bytes) -> Result<CameraAimAssistItemSettings, ProtocolError> {
    let item_id = buf.read_string()?;
    let category = buf.read_string()?;
    Ok(CameraAimAssistItemSettings { item_id, category })
}

fn write_string_array(buf: &mut BytesMut, arr: &[String]) -> Result<(), ProtocolError> {
    buf.write_unsigned_var_int(arr.len() as u32);
    for s in arr {
        buf.write_string(s);
    }
    Ok(())
}

fn read_string_array(buf: &mut Bytes) -> Result<Vec<String>, ProtocolError> {
    let count = buf.read_unsigned_var_int()? as usize;
    let mut arr = Vec::with_capacity(count);
    for _ in 0..count {
        arr.push(buf.read_string()?);
    }
    Ok(arr)
}

fn write_optional_string(buf: &mut BytesMut, opt: &Option<String>) {
    if let Some(s) = opt {
        buf.put_u8(1);
        buf.write_string(s);
    } else {
        buf.put_u8(0);
    }
}

fn read_optional_string(buf: &mut Bytes) -> Result<Option<String>, ProtocolError> {
    if buf.remaining() < 1 {
        return Err(ProtocolError::BufferUnderflow);
    }
    if buf.get_u8() != 0 {
        Ok(Some(buf.read_string()?))
    } else {
        Ok(None)
    }
}

fn write_optional_i32_le(buf: &mut BytesMut, opt: Option<i32>) {
    if let Some(val) = opt {
        buf.put_u8(1);
        buf.put_i32_le(val);
    } else {
        buf.put_u8(0);
    }
}

fn read_optional_i32_le(buf: &mut Bytes) -> Result<Option<i32>, ProtocolError> {
    if buf.remaining() < 1 {
        return Err(ProtocolError::BufferUnderflow);
    }
    if buf.get_u8() != 0 {
        if buf.remaining() < 4 {
            return Err(ProtocolError::BufferUnderflow);
        }
        Ok(Some(buf.get_i32_le()))
    } else {
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip_v766_empty() {
        let packet = CameraAimAssistPresetsPacket::new();

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 766).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = CameraAimAssistPresetsPacket::deserialize(&mut read_buf, 766).unwrap();

        assert!(decoded.categories.is_empty());
        assert!(decoded.presets.is_empty());
    }

    #[test]
    fn test_roundtrip_v766_with_data() {
        let mut packet = CameraAimAssistPresetsPacket::new();

        let mut cat_wrapper = CameraAimAssistCategories::default();
        cat_wrapper.identifier = "test_id".into();
        let mut category = CameraAimAssistCategory::default();
        category.name = "test_cat".into();
        category
            .entity_priorities
            .push(CameraAimAssistPriority::new("entity1", 10));
        category
            .block_priorities
            .push(CameraAimAssistPriority::new("block1", 5));
        category.entity_default_priorities = Some(1);
        cat_wrapper.categories.push(category);
        packet.categories.push(cat_wrapper);

        let mut preset = CameraAimAssistPresetDefinition::default();
        preset.identifier = "preset1".into();
        preset.categories = "cat_str".into();
        preset.exclusion_list.push("exclude1".into());
        preset.liquid_targeting_list.push("water".into());
        preset
            .item_settings
            .push(CameraAimAssistItemSettings::new("item1", "cat1"));
        preset.default_item_settings = Some("default".into());
        packet.presets.push(preset);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 766).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = CameraAimAssistPresetsPacket::deserialize(&mut read_buf, 766).unwrap();

        assert_eq!(decoded.categories.len(), 1);
        assert_eq!(decoded.categories[0].identifier, "test_id");
        assert_eq!(decoded.categories[0].categories[0].name, "test_cat");
        assert_eq!(decoded.presets.len(), 1);
        assert_eq!(decoded.presets[0].identifier, "preset1");
        assert_eq!(decoded.presets[0].categories, "cat_str");
    }

    #[test]
    fn test_roundtrip_v776_with_operation() {
        let mut packet = CameraAimAssistPresetsPacket::new();
        packet.operation = CameraAimAssistOperation::AddToExisting;

        let mut cat_wrapper = CameraAimAssistCategories::default();
        cat_wrapper.identifier = "test".into();
        packet.categories.push(cat_wrapper);

        let mut preset = CameraAimAssistPresetDefinition::default();
        preset.identifier = "preset".into();
        // Note: v776 doesn't write categories string in preset
        preset.exclusion_list.push("exclude".into());
        packet.presets.push(preset);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 776).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = CameraAimAssistPresetsPacket::deserialize(&mut read_buf, 776).unwrap();

        assert_eq!(decoded.operation, CameraAimAssistOperation::AddToExisting);
        assert_eq!(decoded.presets[0].categories, ""); // Not read in v776
    }

    #[test]
    fn test_roundtrip_v800_category_definitions() {
        let mut packet = CameraAimAssistPresetsPacket::new();
        packet.operation = CameraAimAssistOperation::Set;

        // v800+ uses category_definitions directly
        let mut category = CameraAimAssistCategory::default();
        category.name = "direct_cat".into();
        category
            .entity_priorities
            .push(CameraAimAssistPriority::new("entity", 100));
        category.block_default_priorities = Some(50);
        packet.category_definitions.push(category);

        let mut preset = CameraAimAssistPresetDefinition::default();
        preset.identifier = "v800_preset".into();
        preset.exclusion_list.push("old_exclude".into());
        preset.hand_settings = Some("hand".into());
        packet.presets.push(preset);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 800).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = CameraAimAssistPresetsPacket::deserialize(&mut read_buf, 800).unwrap();

        assert!(decoded.categories.is_empty()); // Not used in v800+
        assert_eq!(decoded.category_definitions.len(), 1);
        assert_eq!(decoded.category_definitions[0].name, "direct_cat");
        assert_eq!(
            decoded.category_definitions[0].block_default_priorities,
            Some(50)
        );
    }

    #[test]
    fn test_roundtrip_v898_new_exclusion_lists() {
        let mut packet = CameraAimAssistPresetsPacket::new();
        packet.operation = CameraAimAssistOperation::Set;

        // v898 category with block_tag_priorities
        let mut category = CameraAimAssistCategory::default();
        category.name = "v898_cat".into();
        category
            .block_tag_priorities
            .push(CameraAimAssistPriority::new("tag1", 25));
        category
            .entity_priorities
            .push(CameraAimAssistPriority::new("entity", 10));
        packet.category_definitions.push(category);

        // v898 preset with separate exclusion lists
        let mut preset = CameraAimAssistPresetDefinition::default();
        preset.identifier = "v898_preset".into();
        preset.block_exclusion_list.push("stone".into());
        preset.entity_exclusion_list.push("creeper".into());
        preset.block_tag_exclusion_list.push("logs".into());
        preset.liquid_targeting_list.push("lava".into());
        packet.presets.push(preset);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 898).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = CameraAimAssistPresetsPacket::deserialize(&mut read_buf, 898).unwrap();

        // Check category
        assert_eq!(
            decoded.category_definitions[0].block_tag_priorities.len(),
            1
        );
        assert_eq!(
            decoded.category_definitions[0].block_tag_priorities[0].name,
            "tag1"
        );

        // Check preset exclusion lists
        assert!(decoded.presets[0].exclusion_list.is_empty()); // Old field not used
        assert_eq!(decoded.presets[0].block_exclusion_list, vec!["stone"]);
        assert_eq!(decoded.presets[0].entity_exclusion_list, vec!["creeper"]);
        assert_eq!(decoded.presets[0].block_tag_exclusion_list, vec!["logs"]);
    }

    #[test]
    fn test_operation_ordinal() {
        assert_eq!(CameraAimAssistOperation::Set.ordinal(), 0);
        assert_eq!(CameraAimAssistOperation::AddToExisting.ordinal(), 1);
        assert_eq!(
            CameraAimAssistOperation::from_ordinal(0),
            CameraAimAssistOperation::Set
        );
        assert_eq!(
            CameraAimAssistOperation::from_ordinal(1),
            CameraAimAssistOperation::AddToExisting
        );
        assert_eq!(
            CameraAimAssistOperation::from_ordinal(255),
            CameraAimAssistOperation::Set
        ); // fallback
    }
}
