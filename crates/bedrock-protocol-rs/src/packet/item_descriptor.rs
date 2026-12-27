//! What a recipe takes: an item, or everything with a tag
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/data/inventory/descriptor/ItemDescriptor.java,
//!              org/cloudburstmc/protocol/bedrock/data/inventory/descriptor/ItemDescriptorType.java,
//!              org/cloudburstmc/protocol/bedrock/data/inventory/descriptor/ItemDescriptorWithCount.java,
//!              org/cloudburstmc/protocol/bedrock/data/inventory/descriptor/DefaultDescriptor.java,
//!              org/cloudburstmc/protocol/bedrock/data/inventory/descriptor/MolangDescriptor.java,
//!              org/cloudburstmc/protocol/bedrock/data/inventory/descriptor/ItemTagDescriptor.java,
//!              org/cloudburstmc/protocol/bedrock/data/inventory/descriptor/DeferredDescriptor.java,
//!              org/cloudburstmc/protocol/bedrock/data/inventory/descriptor/ComplexAliasDescriptor.java,
//!              org/cloudburstmc/protocol/bedrock/data/inventory/descriptor/InvalidDescriptor.java
//! Link: https://github.com/CloudburstMC/Protocol/tree/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/data/inventory/descriptor

use bytes::{BufMut, Bytes, BytesMut};

use crate::types::{ProtocolError, ProtocolResult, VarIntRead, VarIntWrite};
use crate::wire::{Codec, Wire};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub enum ItemDescriptor {
    /// Nothing
    #[default]
    Invalid,
    /// One item. It has its runtime id before 2168 and its identifier since then, so a recipe for
    /// all versions needs both.
    Default {
        item_id: i32,
        aux_value: i32,
        identifier: Option<String>,
    },
    Molang {
        tag_expression: String,
        molang_version: i16,
    },
    ItemTag {
        item_tag: String,
    },
    /// Before 2168
    Deferred {
        full_name: String,
        aux_value: i32,
    },
    /// Before 2168
    ComplexAlias {
        name: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct ItemDescriptorWithCount {
    pub descriptor: ItemDescriptor,
    pub count: i32,
}

impl ItemDescriptorWithCount {
    pub fn empty() -> Self {
        Self::default()
    }

    pub fn default_item(item_id: i32, aux_value: i32, count: i32) -> Self {
        Self { descriptor: ItemDescriptor::Default { item_id, aux_value, identifier: None }, count }
    }

    pub fn default_item_with_identifier(
        item_id: i32,
        aux_value: i32,
        identifier: impl Into<String>,
        count: i32,
    ) -> Self {
        Self { descriptor: ItemDescriptor::Default { item_id, aux_value, identifier: Some(identifier.into()) }, count }
    }

    pub fn item_tag(tag: impl Into<String>, count: i32) -> Self {
        Self { descriptor: ItemDescriptor::ItemTag { item_tag: tag.into() }, count }
    }

    pub fn is_empty(&self) -> bool {
        self.descriptor == ItemDescriptor::Invalid
    }
}

impl ItemDescriptor {
    /// `ItemDescriptorType.ordinal()`
    fn ordinal(&self) -> u8 {
        match self {
            Self::Invalid => 0,
            Self::Default { .. } => 1,
            Self::Molang { .. } => 2,
            Self::ItemTag { .. } => 3,
            Self::Deferred { .. } => 4,
            Self::ComplexAlias { .. } => 5,
        }
    }

    /// `writeItemDescriptor` before 2168
    fn write_plain(&self, buf: &mut BytesMut) {
        match self {
            Self::Invalid => {}
            Self::Default { item_id, aux_value, .. } => {
                buf.put_i16_le(*item_id as i16);
                if *item_id != 0 {
                    buf.put_i16_le(*aux_value as i16);
                }
            }
            Self::Molang { tag_expression, molang_version } => {
                buf.write_string(tag_expression);
                buf.put_u8(*molang_version as u8);
            }
            Self::ItemTag { item_tag } => buf.write_string(item_tag),
            Self::Deferred { full_name, aux_value } => {
                buf.write_string(full_name);
                buf.put_i16_le(*aux_value as i16);
            }
            Self::ComplexAlias { name } => buf.write_string(name),
        }
    }

    fn read_plain(buf: &mut Bytes) -> ProtocolResult<Self> {
        Ok(match buf.read_u8()? {
            0 => Self::Invalid,
            1 => {
                let item_id = buf.read_i16_le()? as i32;
                let aux_value = if item_id != 0 { buf.read_i16_le()? as i32 } else { 0 };
                Self::Default { item_id, aux_value, identifier: None }
            }
            2 => Self::Molang { tag_expression: buf.read_string()?, molang_version: buf.read_u8()? as i16 },
            3 => Self::ItemTag { item_tag: buf.read_string()? },
            4 => Self::Deferred { full_name: buf.read_string()?, aux_value: buf.read_i16_le()? as i32 },
            5 => Self::ComplexAlias { name: buf.read_string()? },
            other => return Err(ProtocolError::InvalidEnumValue(other as i32)),
        })
    }

    /// The content of the types that are left since 2168
    fn write_named(&self, buf: &mut BytesMut) -> ProtocolResult<()> {
        match self {
            Self::Invalid => {}
            Self::Default { aux_value, identifier, .. } => {
                let identifier = identifier
                    .as_deref()
                    .ok_or_else(|| ProtocolError::SerializeError("Ingredients need an identifier since 2168".into()))?;
                buf.write_string(identifier);
                buf.write_var_int(*aux_value);
            }
            Self::Molang { tag_expression, molang_version } => {
                buf.write_string(tag_expression);
                buf.put_i16_le(*molang_version);
            }
            Self::ItemTag { item_tag } => buf.write_string(item_tag),
            Self::Deferred { .. } | Self::ComplexAlias { .. } => {
                return Err(ProtocolError::SerializeError(format!("{self:?} can't be written since 2168")))
            }
        }
        Ok(())
    }

    fn read_named(ordinal: u32, buf: &mut Bytes) -> ProtocolResult<Self> {
        Ok(match ordinal {
            0 => Self::Invalid,
            1 => Self::Default { item_id: 0, identifier: Some(buf.read_string()?), aux_value: buf.read_var_int()? },
            2 => Self::Molang { tag_expression: buf.read_string()?, molang_version: buf.read_i16_le()? },
            3 => Self::ItemTag { item_tag: buf.read_string()? },
            other => return Err(ProtocolError::InvalidEnumValue(other as i32)),
        })
    }
}

/// The names of the types since 2168
const TYPE_NAMES: [&str; 3] = ["name", "molang", "item_tag"];
/// Written since 2168 where a descriptor has no aux value
const ANY_AUX: i32 = i16::MAX as i32;

/// `writeIngredient`: the ingredients of a recipe
impl Wire for ItemDescriptorWithCount {
    fn write(&self, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        let ordinal = self.descriptor.ordinal();
        if version < 2168 {
            buf.put_u8(ordinal);
            self.descriptor.write_plain(buf);
        } else {
            buf.write_unsigned_var_int(ordinal.min(1) as u32);
            if let Some(name) = (ordinal as usize).checked_sub(1).and_then(|index| TYPE_NAMES.get(index)) {
                buf.write_string(name);
            }
            self.descriptor.write_named(buf)?;
            if matches!(self.descriptor, ItemDescriptor::Invalid | ItemDescriptor::ItemTag { .. }) {
                buf.write_var_int(ANY_AUX);
            }
        }
        buf.write_var_int(self.count);
        Ok(())
    }

    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<Self> {
        let descriptor = if version < 2168 {
            ItemDescriptor::read_plain(buf)?
        } else {
            let ordinal = if buf.read_unsigned_var_int()? == 0 {
                0
            } else {
                let name = buf.read_string()?;
                let index = TYPE_NAMES.iter().position(|known| *known == name);
                1 + index.ok_or_else(|| ProtocolError::DeserializeError(format!("Unknown item descriptor {name}")))?
            };
            let descriptor = ItemDescriptor::read_named(ordinal as u32, buf)?;
            if matches!(descriptor, ItemDescriptor::Invalid | ItemDescriptor::ItemTag { .. }) {
                buf.read_var_int()?;
            }
            descriptor
        };
        Ok(Self { descriptor, count: buf.read_var_int()? })
    }
}

/// `writeIngredient2`: the ingredients of a request, since 2168
pub(super) struct RequestIngredient;
impl Codec<ItemDescriptorWithCount> for RequestIngredient {
    fn write(ingredient: &ItemDescriptorWithCount, buf: &mut BytesMut, _: i32) -> ProtocolResult<()> {
        let ordinal = ingredient.descriptor.ordinal();
        buf.put_slice(&[ordinal, ordinal]);
        ingredient.descriptor.write_named(buf)?;
        buf.put_u16_le(ingredient.count as u16);
        Ok(())
    }

    fn read(buf: &mut Bytes, _: i32) -> ProtocolResult<ItemDescriptorWithCount> {
        let ordinal = buf.read_unsigned_var_int()?;
        buf.read_u8()?;
        let descriptor = ItemDescriptor::read_named(ordinal, buf)?;
        Ok(ItemDescriptorWithCount { descriptor, count: buf.read_u16_le()? as i32 })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes<C: Codec<ItemDescriptorWithCount>>(ingredient: &ItemDescriptorWithCount, version: i32) -> Vec<u8> {
        let mut buf = BytesMut::new();
        C::write(ingredient, &mut buf, version).unwrap();
        let written = buf.to_vec();
        let mut rest = buf.freeze();
        let read = C::read(&mut rest, version).unwrap();
        assert!(rest.is_empty());
        let mut again = BytesMut::new();
        C::write(&read, &mut again, version).unwrap();
        assert_eq!(again.to_vec(), written);
        written
    }

    #[test]
    fn an_item_has_a_number_before_2168_and_a_name_since() {
        let stick = ItemDescriptorWithCount::default_item_with_identifier(300, 32767, "a:b", 2);
        assert_eq!(bytes::<crate::wire::Own>(&stick, 2167), [1, 44, 1, 255, 127, 4]);
        assert_eq!(
            bytes::<crate::wire::Own>(&stick, 2168),
            [&[1, 4][..], b"name", &[3], b"a:b", &[254, 255, 3, 4]].concat()
        );
        assert_eq!(bytes::<RequestIngredient>(&stick, 2168), [&[1, 1, 3][..], b"a:b", &[254, 255, 3, 2, 0]].concat());
    }

    #[test]
    fn nothing_and_tags_have_an_aux_value_in_recipes_since_2168() {
        let empty = ItemDescriptorWithCount::empty();
        assert_eq!(bytes::<crate::wire::Own>(&empty, 924), [0, 0]);
        assert_eq!(bytes::<crate::wire::Own>(&empty, 2168), [0, 254, 255, 3, 0]);
        assert_eq!(bytes::<RequestIngredient>(&empty, 2168), [0, 0, 0, 0]);
        let tag = ItemDescriptorWithCount::item_tag("t", 1);
        assert_eq!(bytes::<crate::wire::Own>(&tag, 924), [3, 1, b't', 2]);
        assert_eq!(
            bytes::<crate::wire::Own>(&tag, 2168),
            [&[1, 8][..], b"item_tag", &[1, b't', 254, 255, 3, 2]].concat()
        );
        assert_eq!(bytes::<RequestIngredient>(&tag, 2168), [3, 3, 1, b't', 1, 0]);
    }

    #[test]
    fn the_deprecated_descriptors_end_with_2168() {
        for descriptor in [
            ItemDescriptor::Deferred { full_name: "a".into(), aux_value: 1 },
            ItemDescriptor::ComplexAlias { name: "a".into() },
        ] {
            let ingredient = ItemDescriptorWithCount { descriptor, count: 1 };
            bytes::<crate::wire::Own>(&ingredient, 1001);
            assert!(ingredient.write(&mut BytesMut::new(), 2168).is_err());
        }
        assert!(ItemDescriptorWithCount::default_item(1, 0, 1).write(&mut BytesMut::new(), 2168).is_err());
    }
}
