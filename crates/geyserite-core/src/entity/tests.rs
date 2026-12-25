//! Runs entities from the packets of the Java server to what Bedrock gets to see.

use std::sync::Arc;

use bedrock_protocol_rs::packet::SetEntityDataPacket;
use bedrock_protocol_rs::types::{entity_data_id, EntityDataValue};
use geyserite_protocol_java::packets::clientbound::{
    ClientboundAddEntityPacket, EntityMetadataEntry, EntityMetadataValue, ObjectData,
};
use geyserite_protocol_java::packets::ClientboundSetEntityDataPacket;

use super::*;
use crate::session::GeyserSession;
use crate::translator::protocol::bedrock::interact::{
    BedrockInteractTranslator, InteractAction, ServerboundInteractPacket,
};
use crate::translator::protocol::java::add_entity::JavaAddEntityTranslator;
use crate::translator::protocol::java::set_entity_data::JavaSetEntityDataTranslator;
use crate::translator::PacketTranslator;

const VILLAGER: i32 = 140;
const ZOMBIE_VILLAGER: i32 = 154;
const TOOLSMITH: i32 = 13;
const NITWIT: i32 = 11;

async fn session() -> GeyserSession {
    crate::geyser::Geyser::init(crate::config::GeyserConfig::default(), None);
    let session = GeyserSession::for_test().await;
    session.player_entity().base().set_valid(true);
    session
}

fn spawn(session: &GeyserSession, id: i32, entity_type: i32) -> Arc<dyn Entity> {
    let packet = ClientboundAddEntityPacket {
        entity_id: id,
        uuid: uuid::Uuid::from_u128(id as u128),
        entity_type,
        x: 1.0,
        y: 64.0,
        z: 1.0,
        velocity_x: 0.0,
        velocity_y: 0.0,
        velocity_z: 0.0,
        pitch: 0.0,
        yaw: 0.0,
        head_yaw: 0.0,
        data: ObjectData::Generic(0),
    };
    JavaAddEntityTranslator.translate(session, packet);
    let entity = session.entity_cache().read().get_entity_by_java_id(id);
    entity.expect("the entity spawned")
}

fn set_data(session: &GeyserSession, id: i32, index: u8, value: EntityMetadataValue) {
    let metadata = vec![EntityMetadataEntry { id: index, value }];
    let packet = ClientboundSetEntityDataPacket { entity_id: id, metadata };
    JavaSetEntityDataTranslator.translate(session, packet);
}

fn villager_data(profession: i32, level: i32) -> EntityMetadataValue {
    EntityMetadataValue::VillagerData { villager_type: 6, profession, level }
}

/// Looks at the entity, and returns the text of the button that shows up.
fn button(session: &GeyserSession, runtime_id: u64) -> Option<String> {
    session.take_sent::<SetEntityDataPacket>();
    let packet = ServerboundInteractPacket {
        action: InteractAction::Mouseover,
        target_runtime_entity_id: runtime_id,
        mouse_x: 0.0,
        mouse_y: 0.0,
        mouse_z: 0.0,
    };
    BedrockInteractTranslator.translate(session, packet);
    session.take_sent::<SetEntityDataPacket>().into_iter().find_map(|packet| {
        assert_eq!(packet.runtime_entity_id, session.player_entity().geyser_id());
        match packet.metadata.get(entity_data_id::INTERACT_TEXT) {
            Some(EntityDataValue::String(text)) => Some(text.clone()),
            _ => None,
        }
    })
}

#[tokio::test]
async fn villagers_wear_the_clothes_of_their_profession() {
    let session = session().await;
    for (id, entity_type, index) in [(5, VILLAGER, 19), (6, ZOMBIE_VILLAGER, 20)] {
        spawn(&session, id, entity_type);
        set_data(&session, id, index, villager_data(TOOLSMITH, 3));
        let sent = session.take_sent::<SetEntityDataPacket>().pop().unwrap().metadata;
        let toolsmith = [
            (entity_data_id::VARIANT, 10),
            (entity_data_id::MARK_VARIANT, 6),
            (entity_data_id::TRADE_TIER, 2),
        ];
        for (id, value) in toolsmith {
            assert_eq!(sent.get(id), Some(&EntityDataValue::Int(value)));
        }
        assert_eq!(sent.entries.len(), 3, "only the changes are sent");
    }
}

#[tokio::test]
async fn looking_at_a_villager_offers_to_trade() {
    let session = session().await;
    let villager = spawn(&session, 5, VILLAGER);
    let look = || button(&session, villager.geyser_id());

    assert_eq!(look().as_deref(), Some(""), "nobody trades without a profession");
    set_data(&session, 5, 19, villager_data(NITWIT, 1));
    assert_eq!(look().as_deref(), Some(""));
    set_data(&session, 5, 19, villager_data(TOOLSMITH, 3));
    assert_eq!(look().as_deref(), Some("action.interact.trade"));

    // Looking away hides it
    assert_eq!(button(&session, 0).as_deref(), Some(""));
    assert_eq!(button(&session, 0), None);
}
