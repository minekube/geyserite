//! Java set equipment translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaSetEquipmentTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaSetEquipmentTranslator.java
//!
//! This translator handles equipment changes for living entities (armor, held items).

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
        // Use session method to find entity (includes session player check)
        let entity = match session.get_entity_by_java_id(packet.entity_id) {
            Some(e) => e,
            None => {
                tracing::trace!("SetEquipment for unknown entity {}", packet.entity_id);
                return;
            }
        };

        // Check if this is a living entity that supports equipment
        if !entity.is_living_entity() {
            tracing::debug!(
                "Attempted to set equipment on non-living entity (type: {})",
                entity.bedrock_entity_type()
            );
            return;
        }

        let player = match &entity {
            EntityRef::SessionPlayer(_) => Some(Avatar::own(session)),
            EntityRef::Cached(entity) => {
                entity.clone().as_player().map(|player| Avatar::player(&player))
            }
        };
        let mut armor_updated = false;
        let mut main_hand_updated = false;
        let mut off_hand_updated = false;

        // Process each equipment entry
        for entry in &packet.equipment {
            // Convert protocol slot to our internal EquipmentSlot
            let slot = convert_equipment_slot(entry.slot);

            // Convert protocol ItemStack to GeyserItemStack
            let item = convert_item_stack(&entry.item);

            if slot == EquipmentSlot::Helmet {
                if let Some(player) = &player {
                    fake_head_provider::update_head(session, player.clone(), &item);
                }
            }

            // Store the equipment in the entity
            entity.set_equipment_slot(slot, item);

            match slot {
                EquipmentSlot::Helmet
                | EquipmentSlot::Chestplate
                | EquipmentSlot::Leggings
                | EquipmentSlot::Boots
                | EquipmentSlot::Body => {
                    armor_updated = true;
                }
                EquipmentSlot::Saddle => {
                    // Saddle updates don't trigger armor packet
                    // but they're stored in the entity
                }
                EquipmentSlot::MainHand => {
                    main_hand_updated = true;
                }
                EquipmentSlot::OffHand => {
                    off_hand_updated = true;
                }
            }
        }

        // Send Bedrock packets for the updates using the Entity trait methods
        // These will use the full item translation with session context
        if armor_updated {
            entity.update_armor(session);
        }
        if main_hand_updated {
            entity.update_main_hand(session);
        }
        if off_hand_updated {
            entity.update_off_hand(session);
        }

        tracing::debug!(
            "Updated equipment for entity {} (geyser_id={}): armor={}, main_hand={}, off_hand={}",
            packet.entity_id,
            entity.geyser_id(),
            armor_updated,
            main_hand_updated,
            off_hand_updated
        );
    }
}

/// Convert protocol equipment slot to internal equipment slot
fn convert_equipment_slot(slot: EquipmentSlotJava) -> EquipmentSlot {
    match slot {
        EquipmentSlotJava::MainHand => EquipmentSlot::MainHand,
        EquipmentSlotJava::OffHand => EquipmentSlot::OffHand,
        EquipmentSlotJava::Boots => EquipmentSlot::Boots,
        EquipmentSlotJava::Leggings => EquipmentSlot::Leggings,
        EquipmentSlotJava::Chestplate => EquipmentSlot::Chestplate,
        EquipmentSlotJava::Helmet => EquipmentSlot::Helmet,
        EquipmentSlotJava::Body => EquipmentSlot::Body,
        EquipmentSlotJava::Saddle => EquipmentSlot::Saddle,
    }
}

/// Convert protocol item stack to GeyserItemStack
///
/// Ported from: `GeyserItemStack.from(session, equipment.getItem())` in
/// `JavaSetEquipmentTranslator.translate` (upstream). Java always passes the item's
/// `DataComponentsPatch` (possibly `null`) straight through; here that patch is
/// `item.data_components` (parsed by `read_data_component_patch` - see
/// `geyserite-protocol-java/src/data/component.rs`), converted to the session-independent
/// `ItemComponents` representation this port uses in place of Java's raw `DataComponents` map.
fn convert_item_stack(item: &ItemStackJava) -> GeyserItemStack {
    if item.is_empty() {
        // Empty item stack - use item ID 0 (air) with count 0
        GeyserItemStack::new(0, 0)
    } else if item.data_components.is_empty() {
        // No component patch on the wire (matches Java's `getDataComponentsPatch() == null`) -
        // keep the bare constructor so `has_non_base_components()` stays false, same as Java's
        // `hasNonBaseComponents()` (`components != null`) would for a null patch.
        GeyserItemStack::new(item.item_id, item.count)
    } else {
        GeyserItemStack::with_data_components(
            item.item_id,
            item.count,
            item.data_components.clone(),
        )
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
            dynamic: false,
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

    #[test]
    fn test_equipment_slot_conversion() {
        assert_eq!(convert_equipment_slot(EquipmentSlotJava::MainHand), EquipmentSlot::MainHand);
        assert_eq!(convert_equipment_slot(EquipmentSlotJava::Helmet), EquipmentSlot::Helmet);
        assert_eq!(convert_equipment_slot(EquipmentSlotJava::Body), EquipmentSlot::Body);
        assert_eq!(convert_equipment_slot(EquipmentSlotJava::Saddle), EquipmentSlot::Saddle);
    }

    #[test]
    fn test_item_stack_conversion() {
        let empty = ItemStackJava::empty();
        let converted = convert_item_stack(&empty);
        assert_eq!(converted.amount(), 0);

        let item = ItemStackJava {
            item_id: 310,
            count: 1,
            data_components: Default::default(),
        };
        let converted = convert_item_stack(&item);
        assert!(converted.amount() > 0);
        assert_eq!(converted.java_id(), 310);
        assert_eq!(converted.amount(), 1);
    }

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundSetEquipmentPacket {
            entity_id: 123,
            equipment: vec![EquipmentEntryJava {
                slot: EquipmentSlotJava::Helmet,
                item: ItemStackJava {
                    item_id: 310,
                    count: 1,
                    data_components: Default::default(),
                },
            }],
        };

        assert_eq!(packet.entity_id, 123);
        assert_eq!(packet.equipment.len(), 1);
        assert_eq!(packet.equipment[0].slot, EquipmentSlotJava::Helmet);
    }

    /// End-to-end: a `ClientboundSetEquipmentPacket` carrying a real `CustomName` data
    /// component on the wire, deserialized by the actual protocol codec (not hand-built in
    /// Rust), must have that name readable off the resulting `GeyserItemStack` after
    /// `convert_item_stack` - proving the whole chain (`read_optional_item_stack` ->
    /// `read_data_component_patch` -> `ItemStackJava.data_components` -> `convert_item_stack`
    /// -> `ItemComponents::from_data_components` -> `GeyserItemStack::custom_name()`) actually
    /// threads real component data through, not just that it compiles.
    ///
    /// This is the exact bug PR #91 identified as blocking: without this fix,
    /// `read_optional_item_stack` discarded every data component on the wire, so
    /// `ItemStackJava.data_components` (formerly a dead `component_data: Vec<u8>` field) was
    /// always empty and `convert_item_stack` never produced anything but a bare
    /// `GeyserItemStack::new(id, count)`.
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
        let packet = ClientboundSetEquipmentPacket::deserialize(&mut bytes)
            .expect("packet should deserialize");

        assert_eq!(packet.entity_id, 42);
        assert_eq!(packet.equipment.len(), 1);
        let java_item = &packet.equipment[0].item;
        assert_eq!(java_item.item_id, 895);
        assert!(
            !java_item.data_components.is_empty(),
            "data component patch should have been parsed, not discarded"
        );

        let converted = convert_item_stack(java_item);
        assert_eq!(converted.java_id(), 895);
        // The NBT TAG_String "Test Sword" round-trips through
        // NbtComponentSerializer::tag_component_to_json as the bare JSON string literal
        // `"Test Sword"` (quotes included) - see MinecraftTypes.readComponent in MCProtocolLib
        // and this crate's `component_from_nbt_tag`/`convert_message` handling of that exact
        // shape (`translator::text::tests::test_convert_message_bare_json_string_literal`).
        assert_eq!(
            converted.custom_name(),
            Some("\"Test Sword\""),
            "CustomName component should have flowed through convert_item_stack, not been discarded"
        );
    }
}
