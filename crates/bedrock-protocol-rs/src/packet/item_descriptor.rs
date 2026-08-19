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
//! and the `v2168`+ format (string item identifiers instead of runtime IDs, see
//! `BedrockCodecHelper_v2168.readIngredient`/`readItemDescriptor`) are NOT implemented here.
//! `MIN_BEDROCK_PROTOCOL` in geyserite-core is 662 and `DEFAULT_BEDROCK_PROTOCOL` is 924, so
//! every version this server can actually negotiate falls in the `[554, 2168)` window that uses
//! exactly the format implemented in this file - versions below 554 fall back to the legacy
//! `ItemData` format `CraftingDataPacket` already used (kept for protocol completeness / the
//! `v291` codec identity), and `v2168`'s string-identifier format is a documented, not-yet-
//! reachable gap consistent with the rest of this crate's `v2168` module (see
//! `codec/v2168/mod.rs`'s own "Known gaps" doc comment, which already lists `CraftingDataPacket`
//! as unported for v2168).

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
    Default { item_id: i32, aux_value: i32 },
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
    pub fn default_item(item_id: i32, aux_value: i32, count: i32) -> Self {
        Self {
            descriptor: ItemDescriptor::Default { item_id, aux_value },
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

/// Read an `ItemDescriptorWithCount` in the `v554`+ wire format.
///
/// Ported from: `BedrockCodecHelper_v554.readIngredient` / `readItemDescriptor`.
pub fn read_ingredient(buf: &mut Bytes) -> Result<ItemDescriptorWithCount, ProtocolError> {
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
pub fn write_ingredient(buf: &mut BytesMut, ingredient: &ItemDescriptorWithCount) {
    buf.put_u8(ingredient.descriptor.descriptor_type().ordinal());
    write_item_descriptor(buf, &ingredient.descriptor);
    buf.write_var_int(ingredient.count);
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
            Ok(ItemDescriptor::Default { item_id, aux_value })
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
        ItemDescriptor::Default { item_id, aux_value } => {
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
        write_ingredient(&mut buf, ingredient);
        let mut read_buf = buf.freeze();
        read_ingredient(&mut read_buf).unwrap()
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
                aux_value: 5
            }
        );
        assert_eq!(decoded.count, 2);
    }

    #[test]
    fn test_default_descriptor_zero_item_id_no_aux() {
        // Matches Java: when itemId == 0, the aux value is not written/read at all.
        let ingredient = ItemDescriptorWithCount::default_item(0, 999, 0);
        let mut buf = BytesMut::new();
        write_ingredient(&mut buf, &ingredient);
        // type(1) + itemId short(2) + count varint(1) = 4 bytes, no aux short
        assert_eq!(buf.len(), 4);
        let mut read_buf = buf.freeze();
        let decoded = read_ingredient(&mut read_buf).unwrap();
        assert_eq!(
            decoded.descriptor,
            ItemDescriptor::Default {
                item_id: 0,
                aux_value: 0
            }
        );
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
