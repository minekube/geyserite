//! Item descriptor types used by recipe ingredients
//!
//! Ported from:
//! - org/cloudburstmc/protocol/bedrock/data/inventory/descriptor/ItemDescriptor.java
//! - org/cloudburstmc/protocol/bedrock/data/inventory/descriptor/ItemDescriptorType.java
//! - org/cloudburstmc/protocol/bedrock/data/inventory/descriptor/ItemDescriptorWithCount.java
//! - org/cloudburstmc/protocol/bedrock/data/inventory/descriptor/DefaultDescriptor.java
//! - org/cloudburstmc/protocol/bedrock/data/inventory/descriptor/MolangDescriptor.java
//! - org/cloudburstmc/protocol/bedrock/data/inventory/descriptor/ItemTagDescriptor.java
//! - org/cloudburstmc/protocol/bedrock/data/inventory/descriptor/DeferredDescriptor.java
//! - org/cloudburstmc/protocol/bedrock/data/inventory/descriptor/ComplexAliasDescriptor.java
//! - org/cloudburstmc/protocol/bedrock/data/inventory/descriptor/InvalidDescriptor.java
//! Link: https://github.com/CloudburstMC/Protocol/tree/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/data/inventory/descriptor
//!
//! Wire format ported from `BedrockCodecHelper_v554.{read,write}Ingredient` /
//! `{read,write}ItemDescriptor`:
//! https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/codec/v554/BedrockCodecHelper_v554.java
//!
//! `CraftingDataSerializer_v685`+ (and everything still supported by this crate, since
//! `MIN_BEDROCK_PROTOCOL` in geyserite-core is 662 > 554) uses this "descriptor" format for
//! recipe ingredients instead of a plain `ItemData`. A descriptor can be:
//! - `Default`: a concrete item + aux/damage value (the common case)
//! - `Molang`: a MoLang expression matching arbitrary items (client-side matching only)
//! - `ItemTag`: matches any item in a Bedrock item tag
//! - `Deferred`: resolved later by the client from a full item name (`@deprecated` since v2168,
//!   still valid wire format at all versions this crate serves)
//! - `ComplexAlias`: a named alias resolved by the client (`@since` v575, `@deprecated` since
//!   v2168) - reading/writing it unconditionally at all `>=554` versions is harmless because no
//!   client below v575 will ever send ordinal 5, and this crate never negotiates a version where
//!   the wire format differs from v554's for this variant.
//!
//! The pre-`v554` ingredient wire format (`v407`..`v553`, a single `VarInt` runtime ID + `VarInt`
//! aux + `VarInt` count, `DefaultDescriptor`-only, see `BedrockCodecHelper_v407.readIngredient`)
//! is NOT implemented here - versions below 554 fall back to the legacy `ItemData` format
//! `CraftingDataPacket` already used (kept for protocol completeness / the `v291` codec identity).
//!
//! `v2168`+ changes the wire format again (`BedrockCodecHelper_v2168.readIngredient`/
//! `readItemDescriptor`/`writeIngredient`/`writeItemDescriptor`): string item identifiers instead
//! of runtime IDs, a descriptor-type string name (`getSerializeName()`: "empty"/"name"/"molang"/
//! "item_tag") instead of a plain ordinal byte, and only `Invalid`/`Default`/`Molang`/`ItemTag`
//! are supported (`Deferred`/`ComplexAlias` are `@deprecated since v2168` and have no v2168 read/
//! write case - Java throws `UnsupportedOperationException` for them). See
//! [`read_ingredient_v2168`]/[`write_ingredient_v2168`].

use bytes::{Buf, BufMut, Bytes, BytesMut};

use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Item descriptor type - ordinal matches
/// `org.cloudburstmc.protocol.bedrock.data.inventory.descriptor.ItemDescriptorType`'s
/// declaration order exactly (it's serialized as this ordinal byte).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum ItemDescriptorType {
    #[default]
    Invalid = 0,
    Default = 1,
    Molang = 2,
    ItemTag = 3,
    Deferred = 4,
    ComplexAlias = 5,
}

impl ItemDescriptorType {
    pub fn from_ordinal(ordinal: u8) -> Result<Self, ProtocolError> {
        match ordinal {
            0 => Ok(Self::Invalid),
            1 => Ok(Self::Default),
            2 => Ok(Self::Molang),
            3 => Ok(Self::ItemTag),
            4 => Ok(Self::Deferred),
            5 => Ok(Self::ComplexAlias),
            _ => Err(ProtocolError::InvalidEnumValue(ordinal as i32)),
        }
    }

    pub fn ordinal(&self) -> u8 {
        *self as u8
    }
}

/// A single recipe ingredient descriptor.
///
/// Ported from the `ItemDescriptor` interface and its implementations (`DefaultDescriptor`,
/// `MolangDescriptor`, `ItemTagDescriptor`, `DeferredDescriptor`, `ComplexAliasDescriptor`,
/// `InvalidDescriptor`).
#[derive(Debug, Clone, PartialEq, Default)]
pub enum ItemDescriptor {
    /// `InvalidDescriptor.INSTANCE` - used for the "empty ingredient slot" sentinel.
    #[default]
    Invalid,
    /// `DefaultDescriptor`: a concrete Bedrock item runtime ID + aux/damage value.
    /// `item_id == 0` means "empty" (matches Java's `itemId == 0` short-circuit).
    ///
    /// `identifier` is the item's Bedrock string identifier (e.g. `"minecraft:stone"`) -
    /// required to write this descriptor at `v2168`+, which wire-encodes `DefaultDescriptor` by
    /// `itemId.getIdentifier()` (a string) instead of a numeric runtime ID (see
    /// `read_ingredient_v2168`/`write_ingredient_v2168`). `None` for descriptors built or
    /// decoded on pre-`v2168` code paths, which never need it - this crate has no item-registry
    /// access to derive a string identifier from a bare runtime ID itself, so callers targeting
    /// `v2168` must supply it.
    Default {
        item_id: i32,
        aux_value: i32,
        identifier: Option<String>,
    },
    /// `MolangDescriptor`: a MoLang tag expression + version byte.
    Molang { tag_expression: String, molang_version: u8 },
    /// `ItemTagDescriptor`: matches any item belonging to a Bedrock item tag.
    ItemTag { item_tag: String },
    /// `DeferredDescriptor`: resolved by the client from a full item identifier string.
    Deferred { full_name: String, aux_value: i32 },
    /// `ComplexAliasDescriptor`: a named alias resolved by the client.
    ComplexAlias { name: String },
}

impl ItemDescriptor {
    pub fn descriptor_type(&self) -> ItemDescriptorType {
        match self {
            ItemDescriptor::Invalid => ItemDescriptorType::Invalid,
            ItemDescriptor::Default { .. } => ItemDescriptorType::Default,
            ItemDescriptor::Molang { .. } => ItemDescriptorType::Molang,
            ItemDescriptor::ItemTag { .. } => ItemDescriptorType::ItemTag,
            ItemDescriptor::Deferred { .. } => ItemDescriptorType::Deferred,
            ItemDescriptor::ComplexAlias { .. } => ItemDescriptorType::ComplexAlias,
        }
    }
}

/// An ingredient: an [`ItemDescriptor`] plus how many of it are required.
///
/// Ported from: `ItemDescriptorWithCount.java`
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ItemDescriptorWithCount {
    pub descriptor: ItemDescriptor,
    pub count: i32,
}

impl ItemDescriptorWithCount {
    /// `ItemDescriptorWithCount.EMPTY` - the "no ingredient required" sentinel.
    pub fn empty() -> Self {
        Self {
            descriptor: ItemDescriptor::Invalid,
            count: 0,
        }
    }

    /// Build a simple concrete-item ingredient (the common case for vanilla recipes).
    ///
    /// Matches Java's `new ItemDescriptorWithCount(new DefaultDescriptor(itemId, auxValue), count)`.
    /// Leaves `identifier` unset - use [`Self::default_item_with_identifier`] for callers that
    /// need this ingredient to be writable at `v2168`+ (see `ItemDescriptor::Default`'s doc).
    pub fn default_item(item_id: i32, aux_value: i32, count: i32) -> Self {
        Self {
            descriptor: ItemDescriptor::Default {
                item_id,
                aux_value,
                identifier: None,
            },
            count,
        }
    }

    /// Build a simple concrete-item ingredient with its Bedrock string identifier attached, so
    /// it can be written at any protocol version this crate serves, including `v2168`+.
    pub fn default_item_with_identifier(
        item_id: i32,
        aux_value: i32,
        identifier: impl Into<String>,
        count: i32,
    ) -> Self {
        Self {
            descriptor: ItemDescriptor::Default {
                item_id,
                aux_value,
                identifier: Some(identifier.into()),
            },
            count,
        }
    }

    /// Build a Bedrock item-tag ingredient.
    pub fn item_tag(tag: impl Into<String>, count: i32) -> Self {
        Self {
            descriptor: ItemDescriptor::ItemTag { item_tag: tag.into() },
            count,
        }
    }

    pub fn is_empty(&self) -> bool {
        matches!(self.descriptor, ItemDescriptor::Invalid)
    }
}

/// Read an `ItemDescriptorWithCount`, dispatching to the correct wire format for the given
/// protocol version. `v554`..`v2167` use [`read_ingredient_v554`]; `v2168`+ uses
/// [`read_ingredient_v2168`].
pub fn read_ingredient(buf: &mut Bytes, version: i32) -> Result<ItemDescriptorWithCount, ProtocolError> {
    if version >= 2168 {
        read_ingredient_v2168(buf)
    } else {
        read_ingredient_v554(buf)
    }
}

/// Write an `ItemDescriptorWithCount`, dispatching to the correct wire format for the given
/// protocol version. See [`read_ingredient`].
pub fn write_ingredient(buf: &mut BytesMut, ingredient: &ItemDescriptorWithCount, version: i32) -> Result<(), ProtocolError> {
    if version >= 2168 {
        write_ingredient_v2168(buf, ingredient)
    } else {
        write_ingredient_v554(buf, ingredient);
        Ok(())
    }
}

/// Read an `ItemDescriptorWithCount` in the `v554`+ wire format.
///
/// Ported from: `BedrockCodecHelper_v554.readIngredient` / `readItemDescriptor`.
pub fn read_ingredient_v554(buf: &mut Bytes) -> Result<ItemDescriptorWithCount, ProtocolError> {
    if buf.remaining() < 1 {
        return Err(ProtocolError::BufferUnderflow);
    }
    let descriptor_type = ItemDescriptorType::from_ordinal(buf.get_u8())?;
    let descriptor = read_item_descriptor(buf, descriptor_type)?;
    let count = buf.read_var_int()?;
    Ok(ItemDescriptorWithCount { descriptor, count })
}

/// Write an `ItemDescriptorWithCount` in the `v554`+ wire format.
///
/// Ported from: `BedrockCodecHelper_v554.writeIngredient` / `writeItemDescriptor`.
pub fn write_ingredient_v554(buf: &mut BytesMut, ingredient: &ItemDescriptorWithCount) {
    buf.put_u8(ingredient.descriptor.descriptor_type().ordinal());
    write_item_descriptor(buf, &ingredient.descriptor);
    buf.write_var_int(ingredient.count);
}

/// Read an `ItemDescriptorWithCount` in the `v2168`+ wire format: an unsigned `VarInt` clamped
/// to `{0, 1}` (0 = invalid, 1 = "read the real type from the following string"), then - if not
/// invalid - a descriptor-type name string (`"name"`/`"molang"`/`"item_tag"`) that determines
/// which case follows, then an unsigned short `count` (not a `VarInt`, unlike v554).
/// `Deferred`/`ComplexAlias` have no v2168 wire representation (Java throws
/// `UnsupportedOperationException` for them) - matches Java's `default: throw new
/// UnsupportedOperationException("ItemDescriptorType")`.
///
/// Ported from: `BedrockCodecHelper_v2168.readIngredient` / `readItemDescriptor`.
/// Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/codec/v2168/BedrockCodecHelper_v2168.java
pub fn read_ingredient_v2168(buf: &mut Bytes) -> Result<ItemDescriptorWithCount, ProtocolError> {
    let clamped_type = buf.read_unsigned_var_int()?;
    let descriptor = if clamped_type == 0 {
        // INVALID: Java still reads a trailing VarInt sentinel (written as 32767) even though
        // no type-name string precedes it in this branch.
        let _sentinel = buf.read_var_int()?;
        ItemDescriptor::Invalid
    } else {
        let type_name = buf.read_string()?;
        match type_name.as_str() {
            "name" => {
                let identifier = buf.read_string()?;
                let aux_value = buf.read_var_int()?;
                ItemDescriptor::Default {
                    // No item registry access in this crate - runtime ID is unresolved for
                    // descriptors decoded off the wire at v2168; callers that need it should
                    // resolve `identifier` themselves.
                    item_id: 0,
                    aux_value,
                    identifier: Some(identifier),
                }
            }
            "molang" => {
                let tag_expression = buf.read_string()?;
                if buf.remaining() < 2 {
                    return Err(ProtocolError::BufferUnderflow);
                }
                let molang_version = buf.get_u16_le() as u8;
                ItemDescriptor::Molang {
                    tag_expression,
                    molang_version,
                }
            }
            "item_tag" => {
                let item_tag = buf.read_string()?;
                let _sentinel = buf.read_var_int()?;
                ItemDescriptor::ItemTag { item_tag }
            }
            other => {
                return Err(ProtocolError::DeserializeError(format!(
                    "unsupported v2168 item descriptor type name '{other}'"
                )));
            }
        }
    };

    // Matches Java's base `readIngredient` (not `readIngredient2`, which is a different method
    // used for ItemStackRequestAction and reads `count` as an unsigned short LE instead).
    let count = buf.read_var_int()?;
    Ok(ItemDescriptorWithCount { descriptor, count })
}

/// Write an `ItemDescriptorWithCount` in the `v2168`+ wire format. See
/// [`read_ingredient_v2168`] for the format description.
///
/// Ported from: `BedrockCodecHelper_v2168.writeIngredient` / `writeItemDescriptor`.
pub fn write_ingredient_v2168(
    buf: &mut BytesMut,
    ingredient: &ItemDescriptorWithCount,
) -> Result<(), ProtocolError> {
    let is_invalid = matches!(ingredient.descriptor, ItemDescriptor::Invalid);
    buf.write_unsigned_var_int(if is_invalid { 0 } else { 1 });

    if !is_invalid {
        let type_name = match &ingredient.descriptor {
            ItemDescriptor::Default { .. } => "name",
            ItemDescriptor::Molang { .. } => "molang",
            ItemDescriptor::ItemTag { .. } => "item_tag",
            ItemDescriptor::Invalid => unreachable!(),
            other => {
                return Err(ProtocolError::SerializeError(format!(
                    "{:?} has no v2168 item descriptor wire representation (Deferred/ComplexAlias are deprecated since v2168)",
                    other.descriptor_type()
                )));
            }
        };
        buf.write_string(type_name);
    }

    match &ingredient.descriptor {
        ItemDescriptor::Invalid => {
            buf.write_var_int(32767);
        }
        ItemDescriptor::Default { aux_value, identifier, .. } => {
            let identifier = identifier.as_deref().ok_or_else(|| {
                ProtocolError::SerializeError(
                    "v2168 DefaultDescriptor requires a Bedrock item identifier string, but none was set - use ItemDescriptorWithCount::default_item_with_identifier".to_string(),
                )
            })?;
            buf.write_string(identifier);
            buf.write_var_int(*aux_value);
        }
        ItemDescriptor::Molang { tag_expression, molang_version } => {
            buf.write_string(tag_expression);
            buf.put_u16_le(*molang_version as u16);
        }
        ItemDescriptor::ItemTag { item_tag } => {
            buf.write_string(item_tag);
            buf.write_var_int(32767);
        }
        _ => unreachable!("filtered above"),
    }

    // See the matching comment in read_ingredient_v2168 - base writeIngredient uses
    // VarInts.writeInt, not writeIngredient2's writeShortLE.
    buf.write_var_int(ingredient.count);
    Ok(())
}

/// Read an ingredient of an item stack request (v2168+). Not the format of recipes: the type is a
/// VarInt and the same number as a byte, tags have no trailing value, and the count is a short.
///
/// Ported from: `BedrockCodecHelper_v2168#readIngredient2`
/// Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/codec/v2168/BedrockCodecHelper_v2168.java
pub fn read_request_ingredient_v2168(buf: &mut Bytes) -> Result<ItemDescriptorWithCount, ProtocolError> {
    let ordinal = buf.read_unsigned_var_int()?;
    if !buf.has_remaining() {
        return Err(ProtocolError::BufferUnderflow);
    }
    buf.get_u8();
    let descriptor = match ordinal {
        0 => ItemDescriptor::Invalid,
        1 => ItemDescriptor::Default {
            identifier: Some(buf.read_string()?),
            aux_value: buf.read_var_int()?,
            item_id: 0,
        },
        2 => {
            let tag_expression = buf.read_string()?;
            if buf.remaining() < 2 {
                return Err(ProtocolError::BufferUnderflow);
            }
            ItemDescriptor::Molang { tag_expression, molang_version: buf.get_u16_le() as u8 }
        }
        3 => ItemDescriptor::ItemTag { item_tag: buf.read_string()? },
        other => return Err(ProtocolError::InvalidEnumValue(other as i32)),
    };
    if buf.remaining() < 2 {
        return Err(ProtocolError::BufferUnderflow);
    }
    Ok(ItemDescriptorWithCount { descriptor, count: buf.get_u16_le() as i32 })
}

/// Counterpart of [`read_request_ingredient_v2168`].
///
/// Ported from: `BedrockCodecHelper_v2168#writeIngredient2`
pub fn write_request_ingredient_v2168(
    buf: &mut BytesMut,
    ingredient: &ItemDescriptorWithCount,
) -> Result<(), ProtocolError> {
    let ordinal = ingredient.descriptor.descriptor_type().ordinal();
    buf.write_unsigned_var_int(ordinal as u32);
    buf.put_u8(ordinal);
    match &ingredient.descriptor {
        ItemDescriptor::Invalid => {}
        ItemDescriptor::Default { aux_value, identifier, .. } => {
            let identifier = identifier.as_deref().ok_or_else(|| {
                ProtocolError::SerializeError("v2168 ingredients need an item identifier".into())
            })?;
            buf.write_string(identifier);
            buf.write_var_int(*aux_value);
        }
        ItemDescriptor::Molang { tag_expression, molang_version } => {
            buf.write_string(tag_expression);
            buf.put_u16_le(*molang_version as u16);
        }
        ItemDescriptor::ItemTag { item_tag } => buf.write_string(item_tag),
        other => {
            return Err(ProtocolError::SerializeError(format!(
                "{:?} can't be written since v2168",
                other.descriptor_type()
            )));
        }
    }
    buf.put_u16_le(ingredient.count as u16);
    Ok(())
}

fn read_item_descriptor(
    buf: &mut Bytes,
    descriptor_type: ItemDescriptorType,
) -> Result<ItemDescriptor, ProtocolError> {
    match descriptor_type {
        ItemDescriptorType::Default => {
            if buf.remaining() < 2 {
                return Err(ProtocolError::BufferUnderflow);
            }
            let item_id = buf.get_i16_le() as i32;
            let aux_value = if item_id != 0 {
                if buf.remaining() < 2 {
                    return Err(ProtocolError::BufferUnderflow);
                }
                buf.get_i16_le() as i32
            } else {
                0
            };
            Ok(ItemDescriptor::Default { item_id, aux_value, identifier: None })
        }
        ItemDescriptorType::Molang => {
            let tag_expression = buf.read_string()?;
            if buf.remaining() < 1 {
                return Err(ProtocolError::BufferUnderflow);
            }
            let molang_version = buf.get_u8();
            Ok(ItemDescriptor::Molang {
                tag_expression,
                molang_version,
            })
        }
        ItemDescriptorType::ItemTag => {
            let item_tag = buf.read_string()?;
            Ok(ItemDescriptor::ItemTag { item_tag })
        }
        ItemDescriptorType::Deferred => {
            let full_name = buf.read_string()?;
            if buf.remaining() < 2 {
                return Err(ProtocolError::BufferUnderflow);
            }
            let aux_value = buf.get_i16_le() as i32;
            Ok(ItemDescriptor::Deferred {
                full_name,
                aux_value,
            })
        }
        ItemDescriptorType::ComplexAlias => {
            let name = buf.read_string()?;
            Ok(ItemDescriptor::ComplexAlias { name })
        }
        ItemDescriptorType::Invalid => Ok(ItemDescriptor::Invalid),
    }
}

fn write_item_descriptor(buf: &mut BytesMut, descriptor: &ItemDescriptor) {
    match descriptor {
        ItemDescriptor::Default { item_id, aux_value, .. } => {
            let empty = *item_id == 0;
            buf.put_i16_le(if empty { 0 } else { *item_id as i16 });
            if !empty {
                buf.put_i16_le(*aux_value as i16);
            }
        }
        ItemDescriptor::Molang {
            tag_expression,
            molang_version,
        } => {
            buf.write_string(tag_expression);
            buf.put_u8(*molang_version);
        }
        ItemDescriptor::ItemTag { item_tag } => {
            buf.write_string(item_tag);
        }
        ItemDescriptor::Deferred {
            full_name,
            aux_value,
        } => {
            buf.write_string(full_name);
            buf.put_i16_le(*aux_value as i16);
        }
        ItemDescriptor::ComplexAlias { name } => {
            buf.write_string(name);
        }
        ItemDescriptor::Invalid => {
            // BedrockCodecHelper_v554#writeItemDescriptor has no case for INVALID:
            // nothing is written beyond the type ordinal already written by write_ingredient.
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roundtrip(ingredient: &ItemDescriptorWithCount) -> ItemDescriptorWithCount {
        let mut buf = BytesMut::new();
        write_ingredient(&mut buf, ingredient, 554).unwrap();
        let mut read_buf = buf.freeze();
        read_ingredient(&mut read_buf, 554).unwrap()
    }

    fn roundtrip_v2168(ingredient: &ItemDescriptorWithCount) -> ItemDescriptorWithCount {
        let mut buf = BytesMut::new();
        write_ingredient(&mut buf, ingredient, 2168).unwrap();
        let mut read_buf = buf.freeze();
        read_ingredient(&mut read_buf, 2168).unwrap()
    }

    #[test]
    fn test_empty_ingredient_roundtrip() {
        let ingredient = ItemDescriptorWithCount::empty();
        let decoded = roundtrip(&ingredient);
        assert!(decoded.is_empty());
        assert_eq!(decoded.count, 0);
    }

    #[test]
    fn test_default_descriptor_roundtrip() {
        let ingredient = ItemDescriptorWithCount::default_item(123, 5, 2);
        let decoded = roundtrip(&ingredient);
        assert_eq!(
            decoded.descriptor,
            ItemDescriptor::Default {
                item_id: 123,
                aux_value: 5,
                identifier: None,
            }
        );
        assert_eq!(decoded.count, 2);
    }

    #[test]
    fn test_default_descriptor_zero_item_id_no_aux() {
        // Matches Java: when itemId == 0, the aux value is not written/read at all.
        let ingredient = ItemDescriptorWithCount::default_item(0, 999, 0);
        let mut buf = BytesMut::new();
        write_ingredient(&mut buf, &ingredient, 554).unwrap();
        // type(1) + itemId short(2) + count varint(1) = 4 bytes, no aux short
        assert_eq!(buf.len(), 4);
        let mut read_buf = buf.freeze();
        let decoded = read_ingredient(&mut read_buf, 554).unwrap();
        assert_eq!(
            decoded.descriptor,
            ItemDescriptor::Default {
                item_id: 0,
                aux_value: 0,
                identifier: None,
            }
        );
    }

    #[test]
    fn test_v2168_empty_ingredient_roundtrip() {
        let ingredient = ItemDescriptorWithCount::empty();
        let decoded = roundtrip_v2168(&ingredient);
        assert!(decoded.is_empty());
        assert_eq!(decoded.count, 0);
    }

    #[test]
    fn test_v2168_default_descriptor_roundtrip() {
        let ingredient =
            ItemDescriptorWithCount::default_item_with_identifier(123, 5, "minecraft:stone", 2);
        let decoded = roundtrip_v2168(&ingredient);
        assert_eq!(
            decoded.descriptor,
            ItemDescriptor::Default {
                // No item registry in this crate to resolve a runtime ID from the wire
                // identifier string - see read_ingredient_v2168's doc.
                item_id: 0,
                aux_value: 5,
                identifier: Some("minecraft:stone".to_string()),
            }
        );
        assert_eq!(decoded.count, 2);
    }

    #[test]
    fn test_v2168_default_descriptor_without_identifier_fails_to_write() {
        let ingredient = ItemDescriptorWithCount::default_item(123, 5, 2);
        let mut buf = BytesMut::new();
        assert!(write_ingredient(&mut buf, &ingredient, 2168).is_err());
    }

    #[test]
    fn test_v2168_item_tag_descriptor_roundtrip() {
        let ingredient = ItemDescriptorWithCount::item_tag("minecraft:planks", 1);
        let decoded = roundtrip_v2168(&ingredient);
        assert_eq!(decoded, ingredient);
    }

    #[test]
    fn test_v2168_molang_descriptor_roundtrip() {
        let ingredient = ItemDescriptorWithCount {
            descriptor: ItemDescriptor::Molang {
                tag_expression: "query.some_expr".to_string(),
                molang_version: 1,
            },
            count: 1,
        };
        let decoded = roundtrip_v2168(&ingredient);
        assert_eq!(decoded, ingredient);
    }

    #[test]
    fn test_v2168_deferred_descriptor_rejected() {
        // Deferred/ComplexAlias are @deprecated since v2168 with no wire representation.
        let ingredient = ItemDescriptorWithCount {
            descriptor: ItemDescriptor::Deferred {
                full_name: "minecraft:custom_item".to_string(),
                aux_value: 7,
            },
            count: 3,
        };
        let mut buf = BytesMut::new();
        assert!(write_ingredient(&mut buf, &ingredient, 2168).is_err());
    }

    #[test]
    fn test_molang_descriptor_roundtrip() {
        let ingredient = ItemDescriptorWithCount {
            descriptor: ItemDescriptor::Molang {
                tag_expression: "query.some_expr".to_string(),
                molang_version: 1,
            },
            count: 1,
        };
        let decoded = roundtrip(&ingredient);
        assert_eq!(decoded, ingredient);
    }

    #[test]
    fn test_item_tag_descriptor_roundtrip() {
        let ingredient = ItemDescriptorWithCount::item_tag("minecraft:planks", 1);
        let decoded = roundtrip(&ingredient);
        assert_eq!(decoded, ingredient);
    }

    #[test]
    fn test_deferred_descriptor_roundtrip() {
        let ingredient = ItemDescriptorWithCount {
            descriptor: ItemDescriptor::Deferred {
                full_name: "minecraft:custom_item".to_string(),
                aux_value: 7,
            },
            count: 3,
        };
        let decoded = roundtrip(&ingredient);
        assert_eq!(decoded, ingredient);
    }

    #[test]
    fn test_complex_alias_descriptor_roundtrip() {
        let ingredient = ItemDescriptorWithCount {
            descriptor: ItemDescriptor::ComplexAlias {
                name: "some_alias".to_string(),
            },
            count: 1,
        };
        let decoded = roundtrip(&ingredient);
        assert_eq!(decoded, ingredient);
    }

    #[test]
    fn test_descriptor_type_ordinals_match_java_enum_order() {
        assert_eq!(ItemDescriptorType::Invalid.ordinal(), 0);
        assert_eq!(ItemDescriptorType::Default.ordinal(), 1);
        assert_eq!(ItemDescriptorType::Molang.ordinal(), 2);
        assert_eq!(ItemDescriptorType::ItemTag.ordinal(), 3);
        assert_eq!(ItemDescriptorType::Deferred.ordinal(), 4);
        assert_eq!(ItemDescriptorType::ComplexAlias.ordinal(), 5);
    }
}
