//! Thrown eggs, which look like the chicken that laid them
//!
//! Ported from: org/geysermc/geyser/entity/type/ThrowableEggEntity.java

use geyserite_protocol_java::data::DataComponentType;
use geyserite_protocol_java::packets::ItemStackJava;

use super::super::living::TEMPERATE_VARIANT;
use super::super::{variants, Cx, EntityClass, Field};
use super::ThrowableItemEntity;
use crate::inventory::GeyserItemStack;
use crate::registry::java::JavaRegistries;

#[derive(Default)]
pub struct ThrowableEggEntity {
    parent: ThrowableItemEntity,
    /// `None` if it is a usual egg
    item: Field<Option<GeyserItemStack>>,
}

impl EntityClass for ThrowableEggEntity {
    inherit!();

    fn set_thrown_item(&self, cx: Cx, item: ItemStackJava) {
        let item = GeyserItemStack::from(&item);
        // It keeps the last one if the server sends an item that doesn't exist
        if !item.is_empty() && cx.session.item_mappings().get_mapping(item.java_id()).is_none() {
            return;
        }
        let variant = cx.registry_component(&item, DataComponentType::ChickenVariant);
        let variant = variant.and_then(|id| cx.variant(JavaRegistries::CHICKEN_VARIANT, id));
        cx.set_enum_property(TEMPERATE_VARIANT, variants::TEMPERATURE[variant.unwrap_or(0)]);
        self.item.set(Some(item));
    }
}

impl ThrowableEggEntity {
    /// What the particles look like when the egg breaks
    pub fn item(&self, cx: Cx) -> GeyserItemStack {
        self.item.get().unwrap_or_else(|| {
            let egg = cx.session.item_mappings().get_by_identifier("minecraft:egg").map(|egg| egg.java_id);
            egg.map_or_else(GeyserItemStack::default, |egg| GeyserItemStack::new(egg, 1))
        })
    }
}
