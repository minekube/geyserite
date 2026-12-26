//! What entities have to know about items
//!
//! Ported from: org/geysermc/geyser/item/type/DyeItem.java

use bedrock_protocol_rs::packet::{EntityEventType, ItemData, LevelSoundEventPacket};
use bedrock_protocol_rs::types::EntityDataValue;
use geyserite_protocol_java::data::{DataComponentType, DataComponentValue, Equippable};
use geyserite_protocol_java::packets::serverbound::Hand;
use geyserite_protocol_java::packets::ItemStackJava;

use super::living::MobEntity;
use super::vehicle::BoatEntity;
use super::Cx;
use crate::entity::{EntityFlag, EquipmentSlot, Vec3f};
use crate::inventory::banner::DyeColor;
use crate::inventory::GeyserItemStack;
use crate::item::EnchantmentComponent;
use crate::level::BoundingBox;
use crate::registry::java::{JavaRegistries, RegistryUnit};
use crate::session::cache::tags::Tag;
use crate::translator::item::{BedrockItemData, ItemTranslator};
use crate::util::item_utils::ItemUtils;
use crate::util::nbt_map::Compound;
use crate::util::InteractionResult;

impl<'a> Cx<'a> {
    pub fn item_in_hand(self, hand: Hand) -> GeyserItemStack {
        let inventory = self.session.player_inventory().read();
        match hand {
            Hand::MainHand => inventory.item_in_hand().clone(),
            Hand::OffHand => inventory.offhand().clone(),
        }
    }

    /// Whether the session player has the item in one of the hands
    pub fn is_player_holding(self, item: &str) -> bool {
        [Hand::MainHand, Hand::OffHand].into_iter().any(|hand| self.is(&self.item_in_hand(hand), item))
    }

    /// Whether this entity has the item in one of its hands
    pub fn is_holding(self, item: &str) -> bool {
        [EquipmentSlot::MainHand, EquipmentSlot::OffHand].into_iter().any(|slot| self.is(&self.equipment(slot), item))
    }

    pub fn identifier(self, item: &GeyserItemStack) -> &'a str {
        let mapping = self.session.item_mappings().get_mapping(item.java_id());
        mapping.map_or("minecraft:air", |mapping| &mapping.java_identifier)
    }

    /// Compares with the name of a vanilla item, without `minecraft:`.
    pub fn is(self, item: &GeyserItemStack, name: &str) -> bool {
        !item.is_empty() && self.identifier(item).strip_prefix("minecraft:") == Some(name)
    }

    pub fn is_spawn_egg(self, item: &GeyserItemStack) -> bool {
        !item.is_empty() && self.identifier(item).ends_with("_spawn_egg")
    }

    /// Whether suspicious stew made of the item has an effect
    pub fn is_suspicious_effect_holder(self, item: &GeyserItemStack) -> bool {
        let identifier = self.identifier(item);
        let holders = crate::registry::r#type::UtilMappings::get().suspicious_effect_holders();
        !item.is_empty() && holders.iter().any(|holder| holder.as_string() == identifier)
    }

    pub fn is_in_tag(self, item: &GeyserItemStack, tag: &Tag<RegistryUnit>) -> bool {
        !item.is_empty() && self.session.java_registries().is(tag, item.java_id())
    }

    pub fn component(self, item: &GeyserItemStack, component: DataComponentType) -> Option<DataComponentValue> {
        if item.is_empty() {
            return None;
        }
        item.get_component(self.identifier(item), &self.session.component_cache().read(), component)
    }

    pub fn equippable(self, item: &GeyserItemStack) -> Option<Equippable> {
        match self.component(item, DataComponentType::Equippable)? {
            DataComponentValue::Equippable(equippable) => Some(*equippable),
            _ => None,
        }
    }

    /// Ported from: `EntityUtils.equipmentUsableByEntity`
    pub fn can_equip(self, equippable: &Equippable) -> bool {
        let id = self.java_type().id() as i32;
        let registries = self.session.java_registries();
        let allowed = equippable.allowed_entities.as_ref();
        allowed.is_none_or(|allowed| registries.is_in_set(JavaRegistries::ENTITY_TYPE, allowed, id))
    }

    /// Name tags without a name do nothing.
    ///
    /// Ported from: `LivingEntity.checkInteractWithNameTag`
    pub fn interact_with_name_tag(self, item: &GeyserItemStack) -> InteractionResult {
        match self.component(item, DataComponentType::CustomName) {
            Some(_) => InteractionResult::Success,
            None => InteractionResult::Pass,
        }
    }

    pub fn is_leashable(self) -> bool {
        self.class().is::<MobEntity>() || self.class().is::<BoatEntity>()
    }

    /// Shows the leash to its holder, or removes it
    ///
    /// Ported from: `Leashable.setLeashHolder`
    pub fn set_leash_holder(self, holder: Option<u64>) {
        if holder.is_none() && !self.is_leashed() {
            return;
        }
        self.set_flag(EntityFlag::Leashed, holder.is_some());
        self.class().set_leash_holder_id(self, holder.map_or(-1, |id| id as i64));
        self.update_bedrock_metadata();
        if holder.is_none() {
            self.play_entity_event(EntityEventType::RemoveLeash, 0);
        }
    }

    pub fn is_leashed(self) -> bool {
        self.base().leash_holder_bedrock_id() != -1
    }

    pub fn is_leashed_to_player(self) -> bool {
        self.base().leash_holder_bedrock_id() == self.session.player_entity().geyser_id() as i64
    }

    /// The middle of the box is at the position
    pub fn bounding_box_at(self, position: Vec3f, width: f64, height: f64) -> BoundingBox {
        BoundingBox::new(position.x.into(), position.y.into(), position.z.into(), width, height, width)
    }
}

/// The order is the one of Java
pub const EQUIPMENT_SLOTS: [EquipmentSlot; 8] = [
    EquipmentSlot::MainHand,
    EquipmentSlot::OffHand,
    EquipmentSlot::Boots,
    EquipmentSlot::Leggings,
    EquipmentSlot::Chestplate,
    EquipmentSlot::Helmet,
    EquipmentSlot::Body,
    EquipmentSlot::Saddle,
];

impl From<geyserite_protocol_java::data::EquipmentSlot> for EquipmentSlot {
    fn from(slot: geyserite_protocol_java::data::EquipmentSlot) -> Self {
        use geyserite_protocol_java::data::EquipmentSlot as Java;
        match slot {
            Java::MainHand => Self::MainHand,
            Java::OffHand => Self::OffHand,
            Java::Boots => Self::Boots,
            Java::Leggings => Self::Leggings,
            Java::Chestplate => Self::Chestplate,
            Java::Helmet => Self::Helmet,
            Java::Body => Self::Body,
            Java::Saddle => Self::Saddle,
        }
    }
}

impl Cx<'_> {
    pub fn translate_item(self, item: &ItemStackJava) -> BedrockItemData {
        ItemTranslator::translate_to_bedrock(self.session, &item.into())
    }

    /// A component that is the id of an entry in a registry, like the variant of a chicken
    pub fn registry_component(self, item: &GeyserItemStack, component: DataComponentType) -> Option<i32> {
        match self.component(item, component)? {
            DataComponentValue::Int(id) => Some(id),
            _ => None,
        }
    }

    pub fn put_nbt(self, id: u32, value: Compound) {
        match nbtx::to_net_bytes(&nbtx::Value::Compound(value)) {
            Ok(bytes) => self.put(id, EntityDataValue::Nbt(bytes)),
            Err(error) => tracing::warn!("Can't write the entity data {id}: {error}"),
        }
    }
}

/// The NBT of the item itself
pub fn item_tag(item: &BedrockItemData) -> Option<Compound> {
    let nbt = item.nbt.as_ref()?;
    match nbtx::from_le_bytes(&mut nbt.as_slice()) {
        Ok(nbtx::Value::Compound(tag)) => Some(tag),
        _ => None,
    }
}

/// An item as part of other NBT
///
/// Ported from: `BedrockItemBuilder.createItemNbt`
pub fn item_nbt(item: &BedrockItemData) -> Compound {
    let name = if item.identifier.is_empty() { "minecraft:air" } else { item.identifier.as_str() };
    let mut nbt = Compound::from([
        ("Name".to_string(), nbtx::Value::String(name.to_string())),
        ("Count".to_string(), nbtx::Value::Byte(item.count as i8)),
        ("Damage".to_string(), nbtx::Value::Short(item.damage)),
    ]);
    if let Some(tag) = item_tag(item) {
        nbt.insert("tag".to_string(), nbtx::Value::Compound(tag));
    }
    nbt
}

impl Cx<'_> {
    pub fn equipment(self, slot: EquipmentSlot) -> GeyserItemStack {
        self.class().equipment(self, slot)
    }

    /// How Bedrock gets the item. Only those in an inventory have a net id.
    pub fn item_data(self, item: &GeyserItemStack) -> ItemData {
        let mut item = ItemTranslator::translate_to_bedrock(self.session, item);
        item.net_id = 0;
        item.to_item_data()
    }

    pub fn main_hand(self) -> GeyserItemStack {
        self.equipment(EquipmentSlot::MainHand)
    }

    /// The color of a dye, like Java numbers them
    pub fn dye_color(self, item: &GeyserItemStack) -> Option<u8> {
        let color = self.identifier(item).strip_prefix("minecraft:")?.strip_suffix("_dye")?;
        DyeColor::from_java_identifier(color).map(|color| color as u8)
    }

    /// The number of the item for this version of Bedrock
    pub fn bedrock_item_id(self, item: &GeyserItemStack) -> i32 {
        self.item_data(item).runtime_id
    }

    pub fn play_sound_event(self, sound: u32) {
        self.session.send_packet(&LevelSoundEventPacket {
            sound,
            position: self.bedrock_position().into(),
            extra_data: -1,
            identifier: ":".to_string(),
            ..Default::default()
        });
    }

    /// Whether the item stays on the entity, like with the curse of binding
    pub fn prevents_armor_change(self, item: &GeyserItemStack) -> bool {
        ItemUtils::has_effect(
            &self.session.java_registries(),
            item,
            EnchantmentComponent::PreventArmorChange,
        )
    }

    pub fn is_repaired_by(self, armor: &GeyserItemStack, item: &GeyserItemStack) -> bool {
        match self.component(armor, DataComponentType::Repairable) {
            Some(DataComponentValue::HolderSet(items)) => {
                let registries = self.session.java_registries();
                registries.is_in_set(JavaRegistries::ITEM, &items, item.java_id())
            }
            _ => false,
        }
    }
}
