//! Item frames, which are blocks with a block entity on Bedrock
//!
//! Ported from: org/geysermc/geyser/entity/type/ItemFrameEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/ItemFrameEntity.java

use bedrock_protocol_rs::packet::{UpdateBlockFlag, UpdateBlockPacket};
use geyserite_protocol_java::packets::clientbound::{Direction, EntityMetadataEntry};
use geyserite_protocol_java::packets::serverbound::Hand;
use geyserite_protocol_java::packets::EntityMetadataValue;
use nbtx::Value;
use parking_lot::Mutex;
use uuid::Uuid;

use super::base::{Entity, EntityBase, Vec3f};
use crate::inventory::GeyserItemStack;
use crate::session::GeyserSession;
use crate::translator::item::ItemTranslator;
use crate::translator::level::block::entity::Position;
use crate::util::block_entity_utils::update_block_entity;
use crate::util::nbt_map::Compound;
use crate::util::InteractionResult;

const DIRECTION: u8 = 8;
const ITEM: u8 = 9;
const ROTATION: u8 = 10;

pub struct ItemFrameEntity {
    base: EntityBase,
    is_glow: bool,
    position: Position,
    content: Mutex<Content>,
}

#[derive(Clone)]
struct Content {
    direction: Direction,
    /// In steps of 45 degrees
    rotation: i32,
    item: Option<GeyserItemStack>,
}

impl ItemFrameEntity {
    pub fn new(
        geyser_id: u64,
        entity_id: i32,
        uuid: Uuid,
        position: Vec3f,
        direction: Direction,
        is_glow: bool,
    ) -> Self {
        let base = EntityBase::with_position(geyser_id, position);
        base.set_entity_id(entity_id);
        base.set_uuid(uuid);
        let block = |axis: f32| axis.floor() as i32;
        Self {
            base,
            is_glow,
            position: (block(position.x), block(position.y), block(position.z)),
            content: Mutex::new(Content { direction, rotation: 0, item: None }),
        }
    }

    pub fn block_position(&self) -> Position {
        self.position
    }

    pub fn spawn(&self, session: &GeyserSession) {
        self.update_block(session);
        self.base.set_valid(true);
    }

    pub fn despawn(&self, session: &GeyserSession) {
        self.send_block(session, session.bedrock_block_id(0));
        self.base.set_valid(false);
    }

    pub fn set_metadata(&self, session: &GeyserSession, metadata: &[EntityMetadataEntry]) {
        let mut changed = false;
        for entry in metadata {
            let mut content = self.content.lock();
            match (entry.id, &entry.value) {
                (DIRECTION, EntityMetadataValue::Direction(direction)) => content.direction = *direction,
                (ITEM, EntityMetadataValue::ItemStack(item)) => {
                    let item = GeyserItemStack::with_data_components(
                        item.item_id,
                        item.count,
                        item.data_components.clone(),
                    );
                    content.item = Some(item).filter(|item| !item.is_empty());
                }
                (ROTATION, EntityMetadataValue::Int(rotation)) => content.rotation = *rotation,
                _ => continue,
            }
            changed = true;
        }
        if changed {
            self.update_block(session);
        }
    }

    /// Ported from: `ItemFrameEntity.updateBlock`
    pub fn update_block(&self, session: &GeyserSession) {
        let content = self.content.lock().clone();
        let Some(mappings) = session.block_mappings() else { return };
        // The palettes have the frames in all directions
        let Some(block) = mappings.item_frame(self.is_glow, content.direction) else { return };
        self.send_block(session, block);

        let (x, y, z) = self.position;
        let id = if self.is_glow { "GlowItemFrame" } else { "ItemFrame" };
        let mut tag = Compound::from([
            ("x".to_string(), Value::Int(x)),
            ("y".to_string(), Value::Int(y)),
            ("z".to_string(), Value::Int(z)),
            ("isMovable".to_string(), Value::Byte(1)),
            ("id".to_string(), Value::String(id.to_string())),
        ]);
        if let Some(item) = &content.item {
            let item = ItemTranslator::item_frame_tag(session, item);
            let rotation = content.rotation as f32 * 45.0;
            tag.insert("Item".to_string(), Value::Compound(item));
            tag.insert("ItemDropChance".to_string(), Value::Float(1.0));
            tag.insert("ItemRotation".to_string(), Value::Float(rotation));
        }
        update_block_entity(session, &Value::Compound(tag), self.position);
    }

    fn send_block(&self, session: &GeyserSession, block: u32) {
        let (x, y, z) = self.position;
        session.send_packet(&UpdateBlockPacket {
            block_position_x: x,
            block_position_y: y,
            block_position_z: z,
            definition_runtime_id: block,
            flags: [UpdateBlockFlag::Priority, UpdateBlockFlag::Network, UpdateBlockFlag::Neighbors].into(),
            data_layer: 0,
        });
    }
}

impl Entity for ItemFrameEntity {
    fn base(&self) -> &EntityBase {
        &self.base
    }

    fn bedrock_entity_type(&self) -> &str {
        if self.is_glow {
            "minecraft:glow_frame"
        } else {
            "minecraft:frame"
        }
    }

    fn handles_interaction_results(&self) -> bool {
        true
    }

    fn interact(&self, session: &GeyserSession, hand: Hand) -> InteractionResult {
        let inventory = session.player_inventory().read();
        let held = match hand {
            Hand::MainHand => inventory.item_in_hand(),
            Hand::OffHand => inventory.offhand(),
        };
        if self.content.lock().item.is_none() && held.is_empty() {
            InteractionResult::Pass
        } else {
            InteractionResult::Success
        }
    }
}

impl std::fmt::Debug for ItemFrameEntity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ItemFrameEntity")
            .field("entity_id", &self.base.entity_id())
            .field("position", &self.position)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use bedrock_protocol_rs::packet::BlockEntityDataPacket;
    use geyserite_protocol_java::packets::clientbound::{
        ClientboundAddEntityPacket, ClientboundRemoveEntitiesPacket, ClientboundSetEntityDataPacket,
        ObjectData,
    };
    use geyserite_protocol_java::data::EntityType;
    use geyserite_protocol_java::packets::ItemStackJava;

    use super::*;
    use crate::config::GeyserConfig;
    use crate::geyser::Geyser;
    use crate::translator::protocol::java::{
        JavaAddEntityTranslator, JavaRemoveEntitiesTranslator, JavaSetEntityDataTranslator,
    };
    use crate::translator::PacketTranslator;
    use crate::util::nbt_map::NbtMapExt;

    #[tokio::test]
    async fn a_frame_is_a_block_that_shows_its_item() {
        Geyser::init(GeyserConfig::default(), None);
        crate::registry::Registries::load();
        let session = GeyserSession::for_test().await;
        let sent = || {
            let blocks: Vec<UpdateBlockPacket> = session.take_sent();
            let tags: Vec<BlockEntityDataPacket> = session.take_sent();
            let blocks: Vec<u32> = blocks.iter().map(|it| it.definition_runtime_id).collect();
            let tags: Vec<Compound> = tags
                .iter()
                .map(|it| nbtx::from_net_bytes(&mut it.data.as_slice()).unwrap())
                .collect();
            (blocks, tags)
        };
        let frame = |direction| {
            session.block_mappings().unwrap().item_frame(true, direction).unwrap()
        };

        let spawn = ClientboundAddEntityPacket {
            entity_id: 7,
            uuid: Uuid::nil(),
            entity_type: EntityType::GlowItemFrame as i32,
            data: ObjectData::Direction(Direction::West),
            x: 1.5,
            y: 64.0,
            z: -0.5,
            velocity_x: 0.0,
            velocity_y: 0.0,
            velocity_z: 0.0,
            pitch: 0.0,
            yaw: 0.0,
            head_yaw: 0.0,
        };
        JavaAddEntityTranslator.translate(&session, spawn);
        let (blocks, tags) = sent();
        assert_eq!(blocks, [frame(Direction::West)]);
        assert_eq!((tags[0].string("id"), tags[0].int("x"), tags[0].int("z")), ("GlowItemFrame", 1, -1));
        assert!(tags[0].compound("Item").is_none());

        let stick = session.item_mappings().get_by_identifier("minecraft:stick").unwrap().java_id;
        let stick = ItemStackJava { item_id: stick, count: 1, ..ItemStackJava::empty() };
        let entry = |id, value| EntityMetadataEntry { id, value };
        let metadata = |metadata| {
            let packet = ClientboundSetEntityDataPacket { entity_id: 7, metadata };
            JavaSetEntityDataTranslator.translate(&session, packet);
            sent()
        };
        let (blocks, tags) = metadata(vec![
            entry(DIRECTION, EntityMetadataValue::Direction(Direction::Up)),
            entry(ITEM, EntityMetadataValue::ItemStack(stick)),
            entry(ROTATION, EntityMetadataValue::Int(3)),
        ]);
        assert_eq!(blocks, [frame(Direction::Up)]);
        assert_eq!(tags[0].compound("Item").unwrap().string("Name"), "minecraft:stick");
        assert_eq!(tags[0]["ItemRotation"], Value::Float(135.0));

        let (_, tags) = metadata(vec![entry(ITEM, EntityMetadataValue::ItemStack(ItemStackJava::empty()))]);
        assert!(tags[0].compound("Item").is_none());
        assert!(metadata(vec![entry(0, EntityMetadataValue::Byte(1))]).0.is_empty());

        JavaRemoveEntitiesTranslator
            .translate(&session, ClientboundRemoveEntitiesPacket { entity_ids: vec![7] });
        assert_eq!(sent().0, [session.bedrock_block_id(0)]);
        assert!(session.item_frame_cache().read().is_empty());
    }
}
