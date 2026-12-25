//! Thrown eggs, which look like the chicken that laid them
//!
//! Ported from: org/geysermc/geyser/entity/type/ThrowableEggEntity.java

use geyserite_protocol_java::data::DataComponentType;
use geyserite_protocol_java::packets::ItemStackJava;

use super::super::living::{temperate_variant, TEMPERATE_VARIANT};
use super::super::{Cx, EntityClass, Field};
use super::ThrowableItemEntity;
use crate::inventory::GeyserItemStack;

#[derive(Default)]
pub struct ThrowableEggEntity {
    parent: ThrowableItemEntity,
    item: Field<Option<GeyserItemStack>>,
}

impl EntityClass for ThrowableEggEntity {
    inherit!();

    fn set_thrown_item(&self, cx: Cx, item: ItemStackJava) {
        let item = GeyserItemStack::from(&item);
        let variant = cx.registry_component(&item, DataComponentType::ChickenVariant);
        cx.set_enum_property(TEMPERATE_VARIANT, temperate_variant(cx, "chicken_variant", variant));
        self.item.set(Some(item));
    }
}

impl ThrowableEggEntity {
    /// What the particles look like when the egg breaks
    pub fn item(&self) -> Option<GeyserItemStack> {
        self.item.get()
    }
}
