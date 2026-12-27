//! Java set equipment translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaSetEquipmentTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaSetEquipmentTranslator.java

use crate::entity::EquipmentSlot;
use crate::inventory::GeyserItemStack;
use crate::session::{EntityRef, GeyserSession};
use crate::skin::{fake_head_provider, Avatar};
use crate::translator::PacketTranslator;

// Re-export protocol packet for java_handler
pub use geyserite_protocol_java::packets::ClientboundSetEquipmentPacket;
pub use geyserite_protocol_java::packets::{EquipmentEntryJava, EquipmentSlotJava, ItemStackJava};

/// Translator for Java set equipment packets
pub struct JavaSetEquipmentTranslator;

impl PacketTranslator<ClientboundSetEquipmentPacket> for JavaSetEquipmentTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetEquipmentPacket) {
        let Some(entity) = session.get_entity_by_java_id(packet.entity_id) else { return };
        if !entity.is_living_entity() {
            return;
        }
        let player = match &entity {
            EntityRef::SessionPlayer(_) => Some(Avatar::own(session)),
            EntityRef::Cached(entity) => entity.clone().as_player_arc().map(|player| Avatar::player(&player)),
        };
        let cx = entity.cx(session);
        let class = cx.class();
        let (mut armor, mut main_hand, mut off_hand) = (false, false, false);
        // A slot can be there any number of times. Only the last item stays, and the others must not
        // ask Mojang for heads.
        let mut last = [0; EquipmentSlotJava::COUNT];
        for (index, entry) in packet.equipment.iter().enumerate() {
            last[entry.slot as usize] = index;
        }
        let entries = packet.equipment.iter().enumerate();
        for (_, entry) in entries.filter(|(index, entry)| last[entry.slot as usize] == *index) {
            let slot = entry.slot.into();
            let item = GeyserItemStack::from(&entry.item);
            match slot {
                EquipmentSlot::MainHand => main_hand = true,
                EquipmentSlot::OffHand => off_hand = true,
                EquipmentSlot::Saddle => {}
                _ => armor = true,
            }
            if let Some(player) = player.as_ref().filter(|_| slot == EquipmentSlot::Helmet) {
                fake_head_provider::update_head(session, player.clone(), &item);
            }
            class.set_equipment(cx, slot, item);
        }
        if armor {
            class.update_armor(cx);
        }
        if main_hand {
            class.update_main_hand(cx);
        }
        if off_hand {
            class.update_off_hand(cx);
        }
    }
}

impl From<EquipmentSlotJava> for EquipmentSlot {
    fn from(slot: EquipmentSlotJava) -> Self {
        match slot {
            EquipmentSlotJava::MainHand => Self::MainHand,
            EquipmentSlotJava::OffHand => Self::OffHand,
            EquipmentSlotJava::Boots => Self::Boots,
            EquipmentSlotJava::Leggings => Self::Leggings,
            EquipmentSlotJava::Chestplate => Self::Chestplate,
            EquipmentSlotJava::Helmet => Self::Helmet,
            EquipmentSlotJava::Body => Self::Body,
            EquipmentSlotJava::Saddle => Self::Saddle,
        }
    }
}

impl JavaSetEquipmentTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaSetEquipmentTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use bedrock_protocol_rs::packet::{PlayerListAction, PlayerListEntry, PlayerListPacket};
    use geyserite_protocol_java::data::component::{ProfileProperty, ResolvableProfile};
    use uuid::Uuid;

    use super::*;
    use crate::entity::PlayerEntity;
    use crate::skin::web::testing::answer_skin;

    async fn next_look(session: &GeyserSession) -> PlayerListEntry {
        for _ in 0..200 {
            if let Some(packet) = session.take_sent::<PlayerListPacket>().pop() {
                let PlayerListAction::Add(mut entries) = packet.action else {
                    panic!("a listed player stays listed");
                };
                return entries.remove(0);
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("it was not sent");
    }

    #[tokio::test]
    async fn a_worn_head_is_painted_on_the_skin_until_it_is_taken_off() {
        let session = Arc::new(GeyserSession::for_test().await);
        session.set_self_ref(&session);
        let player = Arc::new(PlayerEntity::new(70, Uuid::from_u128(70), Some("Alex".into()), None));
        player.set_listed(true);
        player.set_entity_id(7);
        session.entity_cache().write().add_player_entity(player.clone());
        player.send_player(&session);

        let mut data_components = geyserite_protocol_java::data::DataComponents::new();
        data_components.set_profile(ResolvableProfile {
            name: Some("Head".to_string()),
            uuid: Some(Uuid::from_u128(71)),
            properties: vec![ProfileProperty {
                name: "textures".to_string(),
                value: answer_skin("wornhead", [9, 8, 7, 255]),
                signature: None,
            }],
            ..Default::default()
        });
        let head = session.item_mappings().get_by_identifier("minecraft:player_head").unwrap();
        let head = ItemStackJava { item_id: head.java_id, count: 1, data_components };
        let wear = |item: ItemStackJava| {
            let equipment = vec![EquipmentEntryJava { slot: EquipmentSlotJava::Helmet, item }];
            let packet = ClientboundSetEquipmentPacket { entity_id: 7, equipment };
            JavaSetEquipmentTranslator.translate(&session, packet);
        };

        wear(head.clone());
        let worn = next_look(&session).await;
        assert_eq!(worn.uuid, Uuid::from_u128(70));
        assert_eq!(worn.skin.skin_data[..4], [9, 8, 7, 255]);
        assert_ne!(worn.skin.skin_data[64 * 16 * 4..][..4], [9, 8, 7, 255]);

        wear(head);
        tokio::time::sleep(Duration::from_millis(150)).await;
        assert!(session.take_sent::<PlayerListPacket>().is_empty(), "it is already there");

        wear(ItemStackJava::empty());
        let own = next_look(&session).await;
        assert_ne!(own.skin.skin_id, worn.skin.skin_id);
        assert_ne!(own.skin.skin_data[..4], [9, 8, 7, 255]);
    }

    #[tokio::test]
    async fn only_the_last_item_of_a_slot_counts() {
        use crate::skin::web::testing::requests;

        let session = GeyserSession::shared_for_test().await;
        let player = Arc::new(PlayerEntity::new(72, Uuid::from_u128(72), Some("Alex".into()), None));
        player.set_entity_id(8);
        session.entity_cache().write().add_player_entity(player.clone());
        player.send_player(&session);
        let head = session.item_mappings().get_by_identifier("minecraft:player_head").unwrap().java_id;
        let name = |index| format!("SameSlot{index}");
        let equipment = (0..50).map(|index| {
            let mut data_components = geyserite_protocol_java::data::DataComponents::new();
            data_components.set_profile(ResolvableProfile {
                name: Some(name(index)),
                dynamic: true,
                ..Default::default()
            });
            let item = ItemStackJava { item_id: head, count: 1, data_components };
            EquipmentEntryJava { slot: EquipmentSlotJava::Helmet, item }
        });
        let packet = ClientboundSetEquipmentPacket { entity_id: 8, equipment: equipment.collect() };
        JavaSetEquipmentTranslator.translate(&session, packet);
        tokio::time::sleep(Duration::from_millis(100)).await;
        let requests = |index| requests(&format!("https://api.mojang.com/users/profiles/minecraft/{}", name(index)));
        assert_eq!((0..50).map(requests).collect::<Vec<_>>(), [vec![0; 49], vec![1]].concat());
    }

    /// End-to-end: a `ClientboundSetEquipmentPacket` carrying a real `CustomName` data
    /// component on the wire, deserialized by the actual protocol codec (not hand-built in
    /// Rust), must have that name readable off the resulting `GeyserItemStack` after
    /// the conversion.
    #[test]
    fn test_custom_name_component_flows_through_wire_to_geyser_item_stack() {
        use bytes::{Bytes, BytesMut};
        use geyserite_protocol_java::packet::write_varint;
        use geyserite_protocol_java::MinecraftPacket;

        let custom_name = "Test Sword";

        // Build the raw wire bytes for a ClientboundSetEquipmentPacket the way the real Java
        // server would send one: entity_id, then one equipment entry (slot byte with no
        // continue bit) whose ItemStack carries a single non-null CustomName (component ID 6)
        // component, encoded as an unnamed NBT TAG_String (tag type 8 + u16 BE length + UTF-8
        // bytes) - matching `MinecraftTypes.writeComponent`/`NbtComponentSerializer` on plain
        // string components, and the `read_nbt`/`skip_nbt` "no name" network NBT format this
        // crate already uses elsewhere (e.g. advancement titles).
        let mut buf = BytesMut::new();
        write_varint(&mut buf, 42); // entity_id
        buf.extend_from_slice(&[EquipmentSlotJava::MainHand as u8]); // slot, no continue bit
        write_varint(&mut buf, 1); // item count
        write_varint(&mut buf, 895); // item_id (arbitrary - e.g. a stone sword's Java ID)
        write_varint(&mut buf, 1); // non-null component count
        write_varint(&mut buf, 0); // null component count
        write_varint(&mut buf, 6); // component ID: CustomName
        buf.extend_from_slice(&[8]); // NBT tag type: TAG_String
        buf.extend_from_slice(&(custom_name.len() as u16).to_be_bytes());
        buf.extend_from_slice(custom_name.as_bytes());

        let mut bytes: Bytes = buf.freeze();
        let packet = ClientboundSetEquipmentPacket::deserialize(&mut bytes).expect("packet should deserialize");

        assert_eq!(packet.entity_id, 42);
        assert_eq!(packet.equipment.len(), 1);
        let java_item = &packet.equipment[0].item;
        assert_eq!(java_item.item_id, 895);
        assert!(!java_item.data_components.is_empty(), "data component patch should have been parsed, not discarded");

        let converted = GeyserItemStack::from(java_item);
        assert_eq!(converted.java_id(), 895);
        // The NBT TAG_String "Test Sword" round-trips through
        // NbtComponentSerializer::tag_component_to_json as the bare JSON string literal
        // `"Test Sword"` (quotes included) - see MinecraftTypes.readComponent in MCProtocolLib
        // and this crate's `component_from_nbt_tag`/`convert_message` handling of that exact
        // shape (`translator::text::tests::test_convert_message_bare_json_string_literal`).
        assert_eq!(
            converted.custom_name().as_deref(),
            Some("\"Test Sword\""),
            "CustomName component should have survived the conversion"
        );
    }
}
