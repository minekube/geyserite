//! Runs entities from the packets of the Java server to what Bedrock gets to see.

use std::sync::Arc;

use bedrock_protocol_rs::packet::{
    AddEntityPacket, AddItemEntityPacket, AnimatePacket, BlockEntityDataPacket, DebugDrawerPacket, EntityEventPacket,
    EntityEventType, InventoryTransactionPacket, InventoryTransactionType, ItemData, MobEquipmentPacket,
    RemoveEntityPacket, SetEntityDataPacket, UpdateAttributesPacket, UpdateBlockPacket, UpdateEquipPacket,
};
use bedrock_protocol_rs::types::{entity_data_id, EntityDataValue, Vector3i};
use geyserite_protocol_java::data::component::{
    DataComponentValue, FireworkExplosion, Fireworks, SwingAnimation, SwingAnimationType,
};
use geyserite_protocol_java::data::{
    DataComponentType, DataComponents, EntityType, ItemStackTemplate, Particle, ParticleData, ParticleType,
};
use geyserite_protocol_java::packets::clientbound::{
    ClientboundAddEntityPacket, ClientboundEntityEventPacket, ClientboundEntityPositionSyncPacket,
    ClientboundMountScreenOpenPacket, ClientboundRemoveEntitiesPacket, ClientboundSwingAnimationPacket, Direction,
    EntityMetadataEntry, EntityMetadataValue, ObjectData, SyncedPosition,
};
use geyserite_protocol_java::packets::serverbound::{Hand, ServerboundInteractPacket as JavaInteractPacket};
use geyserite_protocol_java::packets::{
    ClientboundSetEntityDataPacket, ClientboundSetEquipmentPacket, ClientboundSetPassengersPacket, EquipmentEntryJava,
    EquipmentSlotJava, ItemStackJava,
};
use nbtx::Value;
use serde_json::json;

use super::*;
use crate::entity::class::{Cx, PlayerClass};
use crate::inventory::GeyserItemStack;
use crate::level::block::JavaBlock;
use crate::level::effect_type::EffectType;
use crate::session::GeyserSession;
use crate::translator::protocol::bedrock::interact::{
    BedrockInteractTranslator, InteractAction, ServerboundInteractPacket,
};
use crate::translator::protocol::bedrock::inventory_transaction::BedrockInventoryTransactionTranslator;
use crate::translator::protocol::java::add_entity::JavaAddEntityTranslator;
use crate::translator::protocol::java::entity_event::JavaEntityEventTranslator;
use crate::translator::protocol::java::entity_position_sync::JavaEntityPositionSyncTranslator;
use crate::translator::protocol::java::inventory::mount_screen_open::JavaMountScreenOpenTranslator;
use crate::translator::protocol::java::remove_entities::JavaRemoveEntitiesTranslator;
use crate::translator::protocol::java::set_entity_data::JavaSetEntityDataTranslator;
use crate::translator::protocol::java::set_equipment::JavaSetEquipmentTranslator;
use crate::translator::protocol::java::set_passengers::JavaSetPassengersTranslator;
use crate::translator::protocol::java::swing_animation::JavaSwingAnimationTranslator;
use crate::translator::text_budget::growing_text;
use crate::translator::PacketTranslator;
use crate::util::nbt_map::Compound;

const VILLAGER: i32 = EntityType::Villager as i32;
const ZOMBIE_VILLAGER: i32 = EntityType::ZombieVillager as i32;
const TOOLSMITH: i32 = 13;
const NITWIT: i32 = 11;

async fn session() -> Arc<GeyserSession> {
    crate::registry::Registries::load();
    let session = GeyserSession::shared_for_test().await;
    session.player_entity().base().set_valid(true);
    session
}

fn spawn(session: &GeyserSession, id: i32, entity_type: i32) -> Arc<dyn Entity> {
    spawn_with(session, id, entity_type, ObjectData::Generic(0))
}

fn spawn_with(session: &GeyserSession, id: i32, entity_type: i32, data: ObjectData) -> Arc<dyn Entity> {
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
        data,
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
    for (id, entity_type, index) in [(5, VILLAGER, 19), (6, ZOMBIE_VILLAGER, 21)] {
        spawn(&session, id, entity_type);
        set_data(&session, id, index, villager_data(TOOLSMITH, 3));
        let sent = session.take_sent::<SetEntityDataPacket>().pop().unwrap().metadata;
        let toolsmith =
            [(entity_data_id::VARIANT, 10), (entity_data_id::MARK_VARIANT, 6), (entity_data_id::TRADE_TIER, 2)];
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

fn item(session: &GeyserSession, identifier: &str) -> ItemStackJava {
    let item_id = session.item_mappings().get_by_identifier(identifier).unwrap().java_id;
    ItemStackJava { item_id, count: 1, data_components: DataComponents::new() }
}

fn wear(session: &GeyserSession, id: i32, slot: EquipmentSlotJava, item: ItemStackJava) {
    let packet = ClientboundSetEquipmentPacket { entity_id: id, equipment: vec![EquipmentEntryJava { slot, item }] };
    JavaSetEquipmentTranslator.translate(session, packet);
}

fn compound(value: Value) -> Compound {
    match value {
        Value::Compound(compound) => compound,
        other => panic!("{other:?} is not a compound"),
    }
}

fn remove(session: &GeyserSession, id: i32) {
    JavaRemoveEntitiesTranslator.translate(session, ClientboundRemoveEntitiesPacket { entity_ids: vec![id] });
}

/// The client only glides itself with an elytra. Others are only shown gliding.
#[tokio::test]
async fn only_the_own_glider_is_an_elytra() {
    use bedrock_protocol_rs::packet::MobArmorEquipmentPacket;

    let session = session().await;
    spawn(&session, 5, EntityType::Zombie as i32);
    let mut glider = item(&session, "minecraft:diamond_chestplate");
    let runtime_id = |identifier| session.item_mappings().get_bedrock_definition(identifier).unwrap();
    let (chestplate, elytra) = (runtime_id("minecraft:diamond_chestplate"), runtime_id("minecraft:elytra"));
    let own_id = session.player_entity().base().entity_id();
    let worn = |id, item: &ItemStackJava| {
        session.take_sent::<MobArmorEquipmentPacket>();
        wear(&session, id, EquipmentSlotJava::Chestplate, item.clone());
        session.take_sent::<MobArmorEquipmentPacket>().pop().unwrap().chestplate.runtime_id
    };
    assert_eq!(worn(own_id, &glider), chestplate);
    glider.data_components.put(DataComponentType::Glider, DataComponentValue::Unit);
    assert_eq!(worn(own_id, &glider), elytra);
    assert_eq!(worn(5, &glider), chestplate);
}

fn move_to(session: &GeyserSession, id: i32, (x, y, z): (f64, f64, f64)) {
    let packet = ClientboundEntityPositionSyncPacket {
        id,
        position: SyncedPosition::End([x, y, z]),
        yaw: 0.0,
        pitch: 0.0,
        head_yaw: 0.0,
        on_ground: false,
    };
    JavaEntityPositionSyncTranslator.translate(session, packet);
}

#[tokio::test]
async fn every_type_is_spawned_as_what_the_client_knows() {
    // These are not entities for the client, or need more than their type
    let others = [
        EntityType::Player,
        EntityType::ItemFrame,
        EntityType::GlowItemFrame,
        EntityType::Painting,
        EntityType::FishingBobber,
        EntityType::Item,
        EntityType::Mannequin,
        EntityType::Marker,
    ];
    let session = session().await;
    for definition in ENTITY_DEFINITIONS.values() {
        let id = definition.entity_type.id() as i32;
        if others.contains(&definition.entity_type) {
            continue;
        }
        session.take_sent::<AddEntityPacket>();
        // The ids after a dragon are those of its parts
        let entity = spawn(&session, 10 * id + 10, id);
        let bedrock = entity.bedrock_definition();
        let sent = session.take_sent::<AddEntityPacket>();
        let own: Vec<_> = sent.iter().filter(|packet| packet.runtime_entity_id == entity.geyser_id()).collect();
        assert_eq!(own.len(), 1, "{:?}", definition.entity_type);
        assert_eq!(own[0].identifier, bedrock.identifier().to_string());
    }
}

#[tokio::test]
async fn orbs_are_entities_that_are_worth_something() {
    let session = session().await;
    let orb = spawn(&session, 5, EntityType::ExperienceOrb as i32);
    let sent = session.take_sent::<AddEntityPacket>().pop().unwrap();
    assert_eq!(sent.identifier, "minecraft:xp_orb");
    assert_eq!(sent.metadata.get(entity_data_id::TRADE_EXPERIENCE), Some(&EntityDataValue::Int(1)));
    remove(&session, 5);
    assert_eq!(session.take_sent::<RemoveEntityPacket>().pop().unwrap().unique_entity_id, orb.geyser_id() as i64);
}

#[tokio::test]
async fn a_horse_is_steered_as_long_as_it_has_a_saddle() {
    const FLAGS: u8 = 18;
    const TAMED: i8 = 0x02;
    let session = session().await;
    let horse = spawn(&session, 5, EntityType::Horse as i32);
    let is_saddled = || {
        let flags = [EntityFlag::Saddled, EntityFlag::CanPowerJump].map(|flag| horse.base().get_flag(flag));
        assert_eq!(flags[0], flags[1]);
        flags[0]
    };
    session.take_sent::<SetEntityDataPacket>();

    wear(&session, 5, EquipmentSlotJava::Saddle, item(&session, "minecraft:saddle"));
    assert!(is_saddled());
    let sent = session.take_sent::<SetEntityDataPacket>().pop().unwrap().metadata;
    assert!(sent.has_flag(EntityFlag::Saddled) && sent.has_flag(EntityFlag::WasdControlled));

    // These don't tell about the saddle anymore
    set_data(&session, 5, FLAGS, EntityMetadataValue::Byte(TAMED));
    assert!(is_saddled() && horse.base().get_flag(EntityFlag::Tamed));

    wear(&session, 5, EquipmentSlotJava::Saddle, ItemStackJava::empty());
    assert!(!is_saddled());
}

#[tokio::test]
async fn a_horse_that_is_fed_opens_its_mouth() {
    const FLAGS: u8 = 18;
    const TAMED_EATING_AND_MOUTH_OPEN: i8 = 0x02 | 0x10 | 0x40;
    for version in [2168, 2259] {
        let session = session().await;
        session.upstream().write().set_protocol_version(version);
        spawn(&session, 5, EntityType::Horse as i32);
        session.take_sent::<SetEntityDataPacket>();

        set_data(&session, 5, FLAGS, EntityMetadataValue::Byte(TAMED_EATING_AND_MOUTH_OPEN));
        let sent = session.take_sent::<SetEntityDataPacket>().pop().unwrap().metadata;
        assert_eq!(sent.get(entity_data_id::HORSE_FLAGS), Some(&EntityDataValue::Long(0x80)), "{version}");
        assert_eq!(sent.get(entity_data_id::CONTAINER_TYPE), Some(&EntityDataValue::Byte(12)));
        let particles = session.take_sent::<EntityEventPacket>().pop().unwrap();
        assert_eq!(particles.event_type, EntityEventType::EatingItem);
    }
}

#[tokio::test]
async fn a_shulker_sticks_to_a_wall() {
    const ATTACHED_FACE: u8 = 16;
    let session = session().await;
    spawn(&session, 5, EntityType::Shulker as i32);
    session.take_sent::<SetEntityDataPacket>();

    set_data(&session, 5, ATTACHED_FACE, EntityMetadataValue::Direction(Direction::East));
    let sent = session.take_sent::<SetEntityDataPacket>().pop().unwrap().metadata;
    assert_eq!(sent.get(entity_data_id::SHULKER_ATTACH_FACE), Some(&EntityDataValue::Byte(5)));
}

#[tokio::test]
async fn a_dropped_item_is_only_spawned_again_if_it_becomes_another() {
    const ITEM: u8 = 8;
    let session = session().await;
    let dropped = spawn(&session, 5, EntityType::Item as i32);
    let set = |identifier: &str, count: i32| {
        let stack = ItemStackJava { count, ..item(&session, identifier) };
        set_data(&session, 5, ITEM, EntityMetadataValue::ItemStack(stack));
        let spawned = session
            .take_sent::<AddItemEntityPacket>()
            .into_iter()
            .map(|it| (it.item_in_hand.runtime_id, it.item_in_hand.count));
        let sizes = session.take_sent::<EntityEventPacket>().into_iter().map(|it| (it.event_type, it.data));
        (spawned.collect::<Vec<_>>(), sizes.collect::<Vec<_>>(), session.take_sent::<RemoveEntityPacket>().len())
    };
    let id = |identifier| session.item_mappings().get_bedrock_definition(identifier).unwrap();
    assert!(!dropped.is_valid(), "nobody knows yet what it is");
    assert_eq!(set("minecraft:diamond", 1), (vec![(id("minecraft:diamond"), 1)], vec![], 0));
    assert!(dropped.is_valid());
    assert_eq!(set("minecraft:diamond", 1), (vec![], vec![], 0));
    assert_eq!(set("minecraft:diamond", 3), (vec![], vec![(EntityEventType::UpdateItemStackSize, 3)], 0));
    assert_eq!(set("minecraft:emerald", 3), (vec![(id("minecraft:emerald"), 3)], vec![], 1));

    // Every translation has the entries of its NBT in another order
    for count in 1..20 {
        let mut stack = ItemStackJava { count, ..item(&session, "minecraft:diamond_sword") };
        let lore = (0..3).map(|line| format!(r#"{{"text":"line {line}"}}"#)).collect();
        stack.data_components.put(DataComponentType::Lore, DataComponentValue::StringList(lore));
        stack.data_components.set_custom_name(r#"{"text":"Sword"}"#.to_string());
        stack.data_components.set_damage(5);
        stack.data_components.put(DataComponentType::Unbreakable, DataComponentValue::Unit);
        set_data(&session, 5, ITEM, EntityMetadataValue::ItemStack(stack));
    }
    assert_eq!(session.take_sent::<AddItemEntityPacket>().len(), 1);
    assert_eq!(session.take_sent::<EntityEventPacket>().len(), 18);
}

#[tokio::test]
async fn an_item_frame_is_a_block_with_the_item_in_it() {
    const ITEM: u8 = 9;
    const ROTATION: u8 = 10;
    let session = session().await;
    let position = Vector3i::new(1, 64, 1);
    let tag = || {
        let packet = session.take_sent::<BlockEntityDataPacket>().pop()?;
        assert_eq!(packet.block_position, position);
        Some(compound(nbtx::from_net_bytes(&mut packet.data.as_slice()).unwrap()))
    };
    let blocks =
        || session.take_sent::<UpdateBlockPacket>().iter().map(|it| it.definition_runtime_id).collect::<Vec<_>>();
    let block_of = |facing| session.block_mappings().unwrap().item_frame(false, facing).unwrap();

    spawn_with(&session, 5, EntityType::ItemFrame as i32, ObjectData::Direction(Direction::Up));
    assert!(session.take_sent::<AddEntityPacket>().is_empty());
    assert_eq!(blocks(), [block_of(Direction::Up)]);
    let empty = tag().unwrap();
    assert_eq!(empty["id"], Value::String("ItemFrame".into()));
    assert!(!empty.contains_key("Item"));

    set_data(&session, 5, ITEM, EntityMetadataValue::ItemStack(item(&session, "minecraft:diamond")));
    set_data(&session, 5, ROTATION, EntityMetadataValue::Int(3));
    let full = tag().unwrap();
    assert_eq!(full["ItemRotation"], Value::Float(135.0));
    assert_eq!(compound(full["Item"].clone())["Name"], Value::String("minecraft:diamond".into()));
    blocks();

    set_data(&session, 5, ITEM, EntityMetadataValue::ItemStack(ItemStackJava::empty()));
    assert!(!tag().unwrap().contains_key("Item"));
    blocks();

    // Another place on Java, but the block is still where it was
    move_to(&session, 5, (9.0, 70.0, 9.0));
    remove(&session, 5);
    let packets = session.take_sent::<UpdateBlockPacket>();
    let [air] = &packets[..] else { panic!("{packets:?}") };
    let place = (air.block_position_x, air.block_position_y, air.block_position_z);
    assert_eq!((place, air.definition_runtime_id), ((1, 64, 1), session.bedrock_block_id(0)));
    assert!(session.item_frame_cache().read().is_empty());
}

#[tokio::test]
async fn a_rocket_knows_how_it_explodes() {
    const ITEM: u8 = 8;
    const EXPLODE: i8 = 17;
    let session = session().await;
    let rocket = spawn(&session, 5, EntityType::FireworkRocket as i32);
    session.take_sent::<SetEntityDataPacket>();

    let mut stack = item(&session, "minecraft:firework_rocket");
    let explosion = FireworkExplosion {
        shape_id: 1,
        colors: vec![0xB02E26],
        fade_colors: vec![],
        has_trail: true,
        has_twinkle: false,
    };
    let fireworks = Fireworks { flight_duration: 2, explosions: vec![explosion] };
    stack.data_components.put(DataComponentType::Fireworks, DataComponentValue::Fireworks(Box::new(fireworks)));
    set_data(&session, 5, ITEM, EntityMetadataValue::ItemStack(stack));
    let sent = session.take_sent::<SetEntityDataPacket>().pop().unwrap().metadata;
    let Some(EntityDataValue::Nbt(tag)) = sent.get(entity_data_id::DISPLAY_FIREWORK) else {
        panic!("{sent:?}");
    };
    let tag = compound(nbtx::from_net_bytes(&mut tag.as_slice()).unwrap());
    let fireworks = compound(tag["Fireworks"].clone());
    assert_eq!(fireworks["Flight"], Value::Byte(2));
    let Value::List(explosions) = &fireworks["Explosions"] else { panic!("{fireworks:?}") };
    let explosion = compound(explosions[0].clone());
    assert_eq!(explosion["FireworkType"], Value::Byte(1));
    assert_eq!(explosion["FireworkTrail"], Value::Byte(1));

    let packet = ClientboundEntityEventPacket { entity_id: 5, event_id: EXPLODE };
    JavaEntityEventTranslator.translate(&session, packet);
    let event = session.take_sent::<EntityEventPacket>().pop().unwrap();
    assert_eq!((event.runtime_entity_id, event.event_type), (rocket.geyser_id(), EntityEventType::FireworkExplode));
}

/// The server only tells the item of an egg if it isn't the usual one.
#[tokio::test]
async fn an_egg_breaks_into_pieces_of_an_egg() {
    use bedrock_protocol_rs::packet::LevelEventPacket;

    const BREAK: i8 = 3;
    let session = session().await;
    spawn(&session, 5, EntityType::Egg as i32);
    session.take_sent::<LevelEventPacket>();
    JavaEntityEventTranslator.translate(&session, ClientboundEntityEventPacket { entity_id: 5, event_id: BREAK });
    let egg = session.item_mappings().get_by_identifier("minecraft:egg").unwrap().bedrock_runtime_id;
    let pieces: Vec<_> = session.take_sent::<LevelEventPacket>().iter().map(|packet| packet.data).collect();
    assert_eq!(pieces, [egg << 16; 6]);
}

/// Everything that needs the height of a zoglin asks the class, like Java's `getBoundingBoxHeight`
#[tokio::test]
async fn a_baby_zoglin_is_as_high_as_it_looks() {
    use bedrock_protocol_rs::packet::LevelEventPacket;

    const VILLAGER_SWEAT: i8 = 42;
    const IS_BABY: u8 = 16;
    let session = session().await;
    let zoglin = spawn(&session, 5, EntityType::Zoglin as i32);
    let splash = || {
        session.take_sent::<LevelEventPacket>();
        JavaEntityEventTranslator
            .translate(&session, ClientboundEntityEventPacket { entity_id: 5, event_id: VILLAGER_SWEAT });
        session.take_sent::<LevelEventPacket>()[0].position.y
    };
    let height = zoglin.definition().height;
    assert_eq!(splash(), 64.0 + height);
    set_data(&session, 5, IS_BABY, EntityMetadataValue::Boolean(true));
    assert_eq!(splash(), 64.0 + height * 0.55);
}

/// A hook that let go doesn't pull again after the client used the rod.
#[tokio::test]
async fn a_hook_that_comes_back_only_pulls_what_it_still_holds() {
    const HOOKED: u8 = 8;
    let session = session().await;
    let pig = spawn(&session, 4, EntityType::Pig as i32);
    let owner_id = session.player_entity().entity_id();
    let hook = spawn_with(&session, 5, EntityType::FishingBobber as i32, ObjectData::Projectile { owner_id });
    let pulled = |hooked: i32, y: f64| {
        set_data(&session, 5, HOOKED, EntityMetadataValue::Int(hooked));
        hook.class().find::<class::projectile::FishingHookEntity>().unwrap().mark_retrieved_by_client();
        session.take_sent::<AddEntityPacket>();
        move_to(&session, 5, (1.0, y, 1.0));
        let metadata = session.take_sent::<AddEntityPacket>().pop().unwrap().metadata;
        metadata.get(entity_data_id::TARGET_EID).cloned()
    };
    assert_eq!(pulled(5, 70.0), Some(EntityDataValue::Long(pig.geyser_id() as i64)));
    assert_eq!(pulled(0, 71.0), None);
}

#[tokio::test]
async fn camels_and_ghasts_tell_what_they_do() {
    const DASHING: u8 = 19;
    const STAYS_STILL: u8 = 19;
    let session = session().await;
    for (id, camel) in [(5, EntityType::Camel), (6, EntityType::CamelHusk)] {
        let camel = spawn(&session, id, camel as i32);
        assert!(camel.base().get_flag(EntityFlag::Tamed), "nobody has to tame them");
        set_data(&session, id, DASHING, EntityMetadataValue::Boolean(true));
        assert!(camel.base().get_flag(EntityFlag::HasDashCooldown));
        set_data(&session, id, DASHING, EntityMetadataValue::Boolean(false));
        assert!(!camel.base().get_flag(EntityFlag::HasDashCooldown));
    }

    spawn(&session, 7, EntityType::HappyGhast as i32);
    session.take_sent::<SetEntityDataPacket>();
    set_data(&session, 7, STAYS_STILL, EntityMetadataValue::Boolean(true));
    let sent = session.take_sent::<SetEntityDataPacket>().pop().unwrap();
    assert_eq!(sent.properties.int_properties.len(), 1);
    assert_eq!(sent.properties.int_properties[0].value, 0);
}

#[tokio::test]
async fn text_on_a_mob_floats_where_the_server_wants_it() {
    const TRANSLATION: u8 = 11;
    let session = session().await;
    let text = spawn(&session, 5, EntityType::TextDisplay as i32);
    let cow = spawn(&session, 6, EntityType::Cow as i32);
    set_data(&session, 5, TRANSLATION, EntityMetadataValue::Vector3 { x: 0.5, y: 1.0, z: 0.25 });
    let shown = || {
        let shape = session.take_sent::<DebugDrawerPacket>().pop().unwrap().shapes.remove(0);
        assert_eq!(shape.id, text.geyser_id());
        (shape.attached_to_entity_id.unwrap() as u64, shape.position.unwrap())
    };
    let (attached_to, on_the_ground) = shown();
    assert_eq!(attached_to, text.geyser_id());

    let set_passengers = |passenger_ids| {
        JavaSetPassengersTranslator.translate(&session, ClientboundSetPassengersPacket { entity_id: 6, passenger_ids });
    };
    set_passengers(vec![5]);
    let seat = text.base().build_entity_data().entries[&entity_data_id::SEAT_OFFSET].clone();
    assert_eq!(seat, EntityDataValue::Vector3f(0.0, 0.2, 0.0));
    let (attached_to, on_cow) = shown();
    assert_eq!(attached_to, cow.geyser_id());
    assert!((on_cow.y - on_the_ground.y - (cow.base().bounding_box_height() - 0.2)).abs() < 1e-4);

    set_passengers(vec![]);
    assert_eq!(shown(), (text.geyser_id(), on_the_ground));
}

#[tokio::test]
async fn text_comes_and_goes_with_its_entity() {
    use crate::entity::spectate::EntitySpectateHelper;

    const TEXT: u8 = 23;
    let session = session().await;
    let text = spawn(&session, 5, EntityType::TextDisplay as i32);
    let shown = || -> Vec<bool> {
        session.take_sent::<DebugDrawerPacket>().iter().map(|packet| packet.shapes[0].kind.is_some()).collect()
    };
    assert_eq!(shown(), [true]);
    // Everything of one packet is one update
    let metadata = [(TEXT, EntityMetadataValue::Component("Shop".into())), (24, EntityMetadataValue::Int(100))];
    let metadata = metadata.into_iter().map(|(id, value)| EntityMetadataEntry { id, value }).collect();
    JavaSetEntityDataTranslator.translate(&session, ClientboundSetEntityDataPacket { entity_id: 5, metadata });
    assert_eq!(shown(), [true]);

    // The camera is inside of it
    EntitySpectateHelper::start(&session, text.clone());
    assert_eq!(shown(), [false]);
    set_data(&session, 5, TEXT, EntityMetadataValue::Component("Closed".into()));
    assert_eq!(shown(), Vec::<bool>::new());
    EntitySpectateHelper::stop(&session);
    assert_eq!(shown(), [true]);

    session.remove_entity(&text);
    assert_eq!(shown(), [false]);
}

/// Only the items in an inventory have one, the client refers to them with it
#[tokio::test]
async fn what_a_mob_holds_has_no_net_id() {
    let session = session().await;
    spawn(&session, 5, EntityType::Zombie as i32);
    let sword = item(&session, "minecraft:iron_sword");
    let stack = GeyserItemStack::from(&sword);
    wear(&session, 5, EquipmentSlotJava::MainHand, sword);
    let held = session.take_sent::<MobEquipmentPacket>().pop().unwrap().item;
    assert!(!held.is_air());
    assert_eq!((held.using_net_id, held.net_id), (false, 0));
    let in_inventory = session.item_data(&stack);
    assert_eq!((in_inventory.using_net_id, in_inventory.net_id), (true, stack.net_id()));
}

#[tokio::test]
async fn an_entity_without_a_name_has_no_name_data() {
    let session = session().await;
    let pig = spawn(&session, 5, EntityType::Pig as i32);
    let name = || pig.base().build_entity_data().entries.get(&entity_data_id::NAME).cloned();
    assert_eq!(name(), None);
    // As for players, whose name is known without it
    pig.base().set_nametag("Pig".to_string());
    assert_eq!(name(), None);
    pig.set_custom_name(
        Some("Porky".to_string()),
        &OwnedNametagContext::for_session(&session).as_context(&session.scoreboard()),
    );
    assert_eq!(name(), Some(EntityDataValue::String("Porky".to_string())));
}

#[tokio::test]
async fn the_heart_of_a_warden_gets_faster_with_its_anger() {
    const ANGER: u8 = 16;
    let session = session().await;
    let warden = spawn(&session, 5, EntityType::Warden as i32);
    let interval = || warden.base().build_entity_data().entries.get(&entity_data_id::HEARTBEAT_INTERVAL_TICKS).cloned();
    assert_eq!(interval(), Some(EntityDataValue::Int(0)));
    set_data(&session, 5, ANGER, EntityMetadataValue::Int(80));
    assert_eq!(interval(), Some(EntityDataValue::Int(10)));
}

fn shown_text(session: &GeyserSession) -> usize {
    // Our own codec doesn't read texts that are as long
    session.sent_packets.lock().drain(..).last().unwrap().len()
}

/// Pictures that are made of text have to fit in
#[tokio::test]
async fn text_displays_have_limits() {
    let session = session().await;
    let pixels = [json!({"text": "█", "color": "#ff5555"}), json!({"text": "█", "color": "blue"})];
    let row = json!({"text": "", "extra": std::iter::repeat_n(pixels, 64).flatten().collect::<Vec<_>>()});
    let rows: Vec<_> = std::iter::repeat_n([row, "\n".into()], 128).flatten().collect();
    let picture = json!({"text": "", "extra": rows}).to_string();
    let text = growing_text(8).to_string();
    let (mut displays, mut sizes) = (Vec::new(), Vec::new());
    for id in 5..45 {
        displays.push(spawn(&session, id, EntityType::TextDisplay as i32));
        set_data(&session, id, 24, EntityMetadataValue::Int(10_000));
        session.take_sent::<DebugDrawerPacket>();
        set_data(
            &session,
            id,
            23,
            EntityMetadataValue::Component(if id == 5 { picture.clone() } else { text.clone() }),
        );
        sizes.push(shown_text(&session));
    }
    // A color and a character for each pixel, and the line breaks
    assert!((128 * 128 * 6..300_000).contains(&sizes[0]), "{}", sizes[0]);
    assert!((100_000..600_000).contains(&sizes[1]), "{}", sizes[1]);
    // What is kept, before the lines are wrapped
    let kept = session.text_display_size().load(std::sync::atomic::Ordering::Relaxed);
    assert!((7_000_000..=8 * 1024 * 1024).contains(&kept), "{kept}: {sizes:?}");
    assert!(sizes.iter().sum::<usize>() < 12_000_000, "{sizes:?}");
    // There is room again when others are gone
    assert!(*sizes.last().unwrap() < 1000, "{sizes:?}");
    session.remove_entity(&displays.remove(1));
    let kept_now = session.text_display_size().load(std::sync::atomic::Ordering::Relaxed);
    assert!(kept_now + 100_000 < kept, "{kept_now} of {kept}");
    session.take_sent::<DebugDrawerPacket>();
    set_data(&session, 44, 23, EntityMetadataValue::Component(text));
    assert!(shown_text(&session) > 100_000);
}

#[tokio::test]
async fn names_of_entities_cannot_become_long() {
    const NAME: u8 = 2;
    let session = session().await;
    let cow = spawn(&session, 5, EntityType::Cow as i32);
    let name = EntityMetadataValue::OptionalComponent(Some(growing_text(3).to_string()));
    set_data(&session, 5, NAME, name);
    let length = cow.base().nametag().len();
    assert!((1000..5000).contains(&length), "{length}");
}

/// Entities with equal values share them, but what a player was told yet is their own.
#[tokio::test]
async fn all_who_see_an_entity_are_told_what_changes() {
    const NAME: u8 = 2;
    let mut sessions = Vec::new();
    for _ in 0..4 {
        let session = session().await;
        spawn(&session, 5, EntityType::Zombie as i32);
        sessions.push(session);
    }
    for name in ["One", "Two", "One"] {
        for session in &sessions {
            session.take_sent::<SetEntityDataPacket>();
            set_data(session, 5, NAME, EntityMetadataValue::OptionalComponent(Some(format!("\"{name}\""))));
            let sent = session.take_sent::<SetEntityDataPacket>();
            let names = sent.iter().filter_map(|packet| packet.metadata.get(entity_data_id::NAME)).collect::<Vec<_>>();
            assert_eq!(names, [&EntityDataValue::String(name.to_string())]);
        }
    }
}

#[tokio::test]
async fn many_changes_of_a_text_display_are_one_update() {
    let session = session().await;
    spawn(&session, 5, EntityType::TextDisplay as i32);
    session.take_sent::<DebugDrawerPacket>();
    let text = "a b".repeat(5000);
    let metadata: Vec<_> = (0..2000)
        .map(|index| match index % 2 {
            0 => EntityMetadataEntry { id: 23, value: EntityMetadataValue::Component(text.clone()) },
            _ => EntityMetadataEntry { id: 24, value: EntityMetadataValue::Int(index % 4) },
        })
        .collect();
    let packet = ClientboundSetEntityDataPacket { entity_id: 5, metadata };
    let started = std::time::Instant::now();
    JavaSetEntityDataTranslator.translate(&session, packet);
    assert!(started.elapsed() < std::time::Duration::from_secs(5), "{:?}", started.elapsed());
    assert_eq!(session.take_sent::<DebugDrawerPacket>().len(), 1);

    // The same again changes nothing
    set_data(&session, 5, 23, EntityMetadataValue::Component(text));
    set_data(&session, 5, 24, EntityMetadataValue::Int(3));
    set_data(&session, 5, 26, EntityMetadataValue::Byte(-1));
    assert_eq!(session.take_sent::<DebugDrawerPacket>().len(), 0);
    set_data(&session, 5, 26, EntityMetadataValue::Byte(7));
    assert_eq!(session.take_sent::<DebugDrawerPacket>().len(), 1);
}

/// Each of these entries would be a packet for the client
#[tokio::test]
async fn repeated_entries_count_once() {
    use geyserite_protocol_java::packets::clientbound::{ClientboundUpdateAttributesPacket, EntityAttribute};

    use crate::translator::protocol::java::update_attributes::JavaUpdateAttributesTranslator;

    const SCALE: i32 = 30;
    let session = session().await;
    let frame = spawn(&session, 5, EntityType::ItemFrame as i32);
    let cow = spawn(&session, 6, EntityType::Cow as i32);
    session.sent_packets.lock().clear();
    let metadata = (0..1001).map(|index| EntityMetadataEntry { id: 10, value: EntityMetadataValue::Int(index % 2) });
    let packet = ClientboundSetEntityDataPacket { entity_id: 5, metadata: metadata.collect() };
    JavaSetEntityDataTranslator.translate(&session, packet);
    assert!(session.sent_packets.lock().len() < 10, "{}", session.sent_packets.lock().len());
    assert!(frame.is_valid());

    session.sent_packets.lock().clear();
    let attributes = (0..1001).map(|index| EntityAttribute {
        attribute_id: SCALE,
        value: f64::from(1 + index % 2),
        modifiers: Vec::new(),
    });
    let packet = ClientboundUpdateAttributesPacket { entity_id: 6, attributes: attributes.collect() };
    JavaUpdateAttributesTranslator.translate(&session, packet);
    assert!(session.sent_packets.lock().len() < 10, "{}", session.sent_packets.lock().len());
    assert_eq!(cow.base().scale(), 1.0);
}

#[tokio::test]
async fn a_panda_only_shows_a_weak_gene_if_it_has_it_twice() {
    const MAIN_GENE: u8 = 21;
    const HIDDEN_GENE: u8 = 22;
    const BROWN: i8 = 4;
    let session = session().await;
    let panda = spawn(&session, 5, EntityType::Panda as i32);
    let variant = || panda.base().build_entity_data().entries.get(&entity_data_id::VARIANT).cloned();
    set_data(&session, 5, MAIN_GENE, EntityMetadataValue::Byte(BROWN));
    assert_eq!(variant(), Some(EntityDataValue::Int(0)));
    set_data(&session, 5, HIDDEN_GENE, EntityMetadataValue::Byte(BROWN));
    assert_eq!(variant(), Some(EntityDataValue::Int(4)));
}

#[tokio::test]
async fn mobs_walk_in_steps_and_fly_off_at_once() {
    let session = session().await;
    session.player_entity().set_position(&session, Vec3f::new(1.0, 64.0, 1.0));
    let cow = spawn(&session, 5, EntityType::Cow as i32);
    let go_to = |x: f64| {
        let packet = ClientboundEntityPositionSyncPacket {
            id: 5,
            position: SyncedPosition::End([x, 64.0, 1.0]),
            yaw: 0.0,
            pitch: 0.0,
            head_yaw: 0.0,
            on_ground: true,
        };
        JavaEntityPositionSyncTranslator.translate(&session, packet);
    };
    let cx = Cx::new(&session, cow.as_ref());

    go_to(4.0);
    let mut way = vec![cow.position().x];
    for _ in 0..4 {
        cx.class().tick(cx);
        way.push(cow.position().x);
    }
    assert_eq!(way, [1.0, 2.0, 3.0, 4.0, 4.0]);

    // Too far away to walk there
    go_to(200.0);
    assert_eq!(cow.position().x, 200.0);
}

/// Java never says that a mob is at its next step at once since the snap is a field of its own.
#[tokio::test]
async fn since_26_40_only_projectiles_are_there_at_once() {
    use bedrock_protocol_rs::packet::{MoveEntityDeltaFlag, MoveEntityDeltaPacket};

    let session = session().await;
    session.player_entity().set_position(&session, Vec3f::new(1.0, 64.0, 1.0));
    for (id, version) in [(5, 1001), (10, 2168)] {
        session.upstream().write().set_protocol_version(version);
        let snaps =
            |packet: MoveEntityDeltaPacket| packet.force_move || packet.has_flag(MoveEntityDeltaFlag::Teleporting);
        for (index, kind, has_field) in
            [(0, EntityType::Cow, false), (1, EntityType::Minecart, false), (2, EntityType::Arrow, true)]
        {
            let entity = spawn(&session, id + index, kind as i32);
            let cx = Cx::new(&session, entity.as_ref());
            session.take_sent::<MoveEntityDeltaPacket>();
            cx.class().move_absolute(cx, entity.position().add(Vec3f::new(3.0, 0.0, 0.0)), cx.rotation(), true, true);
            cx.class().tick(cx);
            let packet = session.take_sent::<MoveEntityDeltaPacket>().remove(0);
            assert!(!packet.has_flag(MoveEntityDeltaFlag::ForceMoveLocalEntity), "{kind:?}");
            assert_eq!(snaps(packet), version == 1001 || has_field, "{kind:?} {version}");
        }
    }
}

#[tokio::test]
async fn a_mob_with_less_than_half_a_heart_is_alive() {
    const HEALTH: u8 = 9;
    let session = session().await;
    spawn(&session, 5, EntityType::Zombie as i32);
    let health = |value| {
        session.take_sent::<UpdateAttributesPacket>();
        set_data(&session, 5, HEALTH, EntityMetadataValue::Float(value));
        let sent = session.take_sent::<UpdateAttributesPacket>().pop().unwrap();
        assert_eq!(sent.attributes[0].name, "minecraft:health");
        sent.attributes[0].value
    };
    assert_eq!(health(7.0), 7.0);
    assert_eq!(health(0.2), 1.0);
    assert_eq!(health(0.0), 0.0);
}

#[tokio::test]
async fn effects_from_a_beacon_are_shown_as_ambient() {
    const PARTICLES: u8 = 10;
    const SPEED: i32 = 0x33EBFF;
    let session = session().await;
    spawn(&session, 5, EntityType::Zombie as i32);
    let color = |alpha: u32, rgb: i32| {
        Particle::with_data(ParticleType::EntityEffect, ParticleData::Color((alpha << 24) as i32 | rgb))
    };
    let visible = |particles| {
        session.take_sent::<SetEntityDataPacket>();
        set_data(&session, 5, PARTICLES, EntityMetadataValue::Particles(particles));
        let sent = session.take_sent::<SetEntityDataPacket>().pop().unwrap();
        sent.metadata.get(entity_data_id::VISIBLE_MOB_EFFECTS).cloned()
    };
    let infested = || Particle::new(ParticleType::Infested);
    let speed = EffectType::Speed.bedrock_id() as i64;
    let other = EffectType::Infested.bedrock_id() as i64;

    assert_eq!(visible(vec![color(255, SPEED)]), Some(EntityDataValue::Long(speed << 1)));
    assert_eq!(visible(vec![color(38, SPEED)]), Some(EntityDataValue::Long(speed << 1 | 1)));
    assert_eq!(visible(vec![color(37, SPEED)]), Some(EntityDataValue::Long(speed << 1)));
    // Each effect has its own bit
    let mixed = vec![color(38, SPEED), infested(), color(255, SPEED)];
    let expected = (speed << 1 | 1) << 14 | (other << 1) << 7 | speed << 1;
    assert_eq!(visible(mixed), Some(EntityDataValue::Long(expected)));
}

#[tokio::test]
async fn the_inventory_of_a_mount_has_room_for_its_chest() {
    const HAS_CHEST: u8 = 19;
    let session = session().await;
    let open = |id, entity_type| {
        let entity = spawn(&session, id, entity_type as i32);
        if entity_type != EntityType::Horse {
            set_data(&session, id, HAS_CHEST, EntityMetadataValue::Boolean(true));
        }
        let packet = ClientboundMountScreenOpenPacket { container_id: id, inventory_columns: 5, entity_id: id };
        JavaMountScreenOpenTranslator.translate(&session, packet);
        let sent = session.take_sent::<UpdateEquipPacket>().pop().unwrap();
        assert_eq!(sent.unique_entity_id, entity.geyser_id() as i64);
        let tag = compound(nbtx::from_net_bytes(&mut sent.tag.as_slice()).unwrap());
        let Value::List(slots) = &tag["slots"] else { panic!("{tag:?}") };
        let slots: Vec<_> = slots.iter().map(|slot| compound(slot.clone())["slotNumber"].clone()).collect();
        // Java never tells the client how many slots there are
        assert_eq!(sent.size, 0);
        let size = session.open_inventory().unwrap().inventory().size() as i32;
        (size, slots)
    };
    let (saddle, armor) = (Value::Int(0), Value::Int(1));
    assert_eq!(open(5, EntityType::Horse), (2, vec![saddle.clone(), armor]));
    assert_eq!(open(6, EntityType::Donkey), (17, vec![saddle]));
}

#[tokio::test]
async fn the_player_is_heard_at_the_target_of_a_teleport() {
    use crate::session::cache::{TeleportCache, TeleportType};
    use bedrock_protocol_rs::packet::LevelSoundEventPacket;

    const SADDLE_BREAK: i8 = 68;
    let session = session().await;
    let player = session.player_entity();
    player.set_position(&session, Vec3f::new(1.0, 64.0, 3.0));
    let heard_at = || {
        let packet = ClientboundEntityEventPacket { entity_id: player.entity_id(), event_id: SADDLE_BREAK };
        JavaEntityEventTranslator.translate(&session, packet);
        session.take_sent::<LevelSoundEventPacket>().pop().unwrap().position
    };
    let at = |x| Vec3f::new(x, 64.0, 3.0).up(player.offset()).into();
    assert_eq!(heard_at(), at(1.0));
    session.set_unconfirmed_teleport(Some(TeleportCache::new(
        &session,
        Vec3f::new(5.0, 64.0, 3.0),
        Vec3f::zero(),
        0.0,
        0.0,
        1,
        TeleportType::KeepVelocity,
    )));
    assert_eq!(heard_at(), at(5.0));
}

#[tokio::test]
async fn the_off_hand_is_tried_if_the_main_hand_does_nothing() {
    let session = session().await;
    let hands = |id, entity_type| {
        let entity = spawn(&session, id, entity_type as i32);
        session.sent_java_packets.lock().clear();
        let packet = InventoryTransactionPacket {
            transaction_type: InventoryTransactionType::ItemUseOnEntity,
            action_type: 0,
            runtime_entity_id: entity.geyser_id(),
            ..Default::default()
        };
        BedrockInventoryTransactionTranslator.translate(&session, packet);
        let sent = std::mem::take(&mut *session.sent_java_packets.lock());
        sent.iter().filter(|(id, _)| *id == JavaInteractPacket::PACKET_ID).count()
    };
    assert_eq!(hands(5, EntityType::Horse), 1, "the player sits down on it");
    assert_eq!(hands(6, EntityType::Zombie), 2);
}

#[tokio::test]
async fn older_clients_get_an_entity_they_know() {
    let session = session().await;
    let kind = EntityType::Frostbite as i32;
    for (id, version, shown) in [(5, 2259, "minecraft:frostbite"), (6, 2225, "minecraft:zombie")] {
        session.upstream().write().set_protocol_version(version);
        spawn(&session, id, kind);
        assert_eq!(session.take_sent::<AddEntityPacket>().pop().unwrap().identifier, shown);
    }
    let shown = |entity, version| ENTITY_DEFINITIONS.get(entity).unwrap().identifier_for(version);
    assert_eq!(shown(EntityType::IceBall, 2168), "minecraft:snowball");
    assert_eq!(shown(EntityType::Zombie, 2168), "minecraft:zombie");
}

#[tokio::test]
async fn cushions_have_their_color_and_one_seat() {
    const COLOR: u8 = 8;
    const BLACK: i32 = 15;
    let session = session().await;
    let cushion = spawn(&session, 5, EntityType::Cushion as i32);
    let color = || cushion.base().build_entity_data().entries.get(&entity_data_id::VARIANT).cloned();
    assert_eq!(color(), Some(EntityDataValue::Int(15)), "white, which Java doesn't send");
    set_data(&session, 5, COLOR, EntityMetadataValue::DyeColor(BLACK));
    assert_eq!(color(), Some(EntityDataValue::Int(0)));

    let look = || button(&session, cushion.geyser_id());
    assert_eq!(look().as_deref(), Some("action.interact.sit"));
    spawn(&session, 6, EntityType::Pig as i32);
    let packet = ClientboundSetPassengersPacket { entity_id: 5, passenger_ids: vec![6] };
    JavaSetPassengersTranslator.translate(&session, packet);
    assert_eq!(look().as_deref(), Some(""));
}

#[tokio::test]
async fn a_frostbite_throws_after_its_ice_ball_and_hits_otherwise() {
    let session = session().await;
    session.upstream().write().set_protocol_version(crate::network::DEFAULT_BEDROCK_PROTOCOL);
    spawn(&session, 5, EntityType::Frostbite as i32);
    // Whether the client was told about the mode, and which one it is
    let swing = |hand| {
        session.take_sent::<SetEntityDataPacket>();
        let animation = SwingAnimation { animation_type: SwingAnimationType::Whack, duration: 6 };
        JavaSwingAnimationTranslator
            .translate(&session, ClientboundSwingAnimationPacket { entity_id: 5, hand, animation });
        let sent = session.take_sent::<SetEntityDataPacket>().pop();
        sent.map(|packet| packet.properties.int_properties.iter().map(|property| property.value).collect::<Vec<_>>())
    };
    spawn_with(&session, 6, EntityType::IceBall as i32, ObjectData::Projectile { owner_id: 5 });
    assert_eq!(swing(Hand::MainHand), Some(vec![1]));
    assert_eq!(swing(Hand::MainHand), Some(vec![0]));
    let attacks = session.take_sent::<EntityEventPacket>();
    assert_eq!(attacks.iter().filter(|event| event.event_type == EntityEventType::AttackStart).count(), 2);

    // Others only move their arm
    spawn(&session, 7, EntityType::Villager as i32);
    let animation = SwingAnimation { animation_type: SwingAnimationType::Whack, duration: 6 };
    JavaSwingAnimationTranslator
        .translate(&session, ClientboundSwingAnimationPacket { entity_id: 7, hand: Hand::MainHand, animation });
    assert_eq!(session.take_sent::<AnimatePacket>().len(), 1);
    assert!(session.take_sent::<EntityEventPacket>().is_empty());
}

#[test]
fn newer_entities_have_their_size() {
    for (entity, identifier, width, height) in [
        (EntityType::Nautilus, "nautilus", 0.95, 0.875),
        (EntityType::ZombieNautilus, "zombie_nautilus", 0.95, 0.875),
        (EntityType::SulfurCube, "sulfur_cube", 0.98, 0.98),
        (EntityType::Frostbite, "frostbite", 0.6, 1.95),
        (EntityType::Cushion, "cushion", 1.0, 0.25),
        (EntityType::IceBall, "ice_ball", 0.25, 0.25),
    ] {
        let definition = ENTITY_DEFINITIONS.get(entity).unwrap();
        assert_eq!(definition.identifier, format!("minecraft:{identifier}"));
        assert_eq!((definition.width, definition.height), (width, height), "{identifier}");
    }
}

#[tokio::test]
async fn an_enderman_holds_its_block() {
    const CARRIED: u8 = 16;
    let session = session().await;
    let enderman = spawn(&session, 5, EntityType::Enderman as i32);
    session.take_sent::<MobEquipmentPacket>();
    let dirt = JavaBlock::by_identifier("minecraft:dirt").unwrap().states().next().unwrap().java_id();
    let cx = Cx::new(&session, enderman.as_ref());
    let held = cx.item_data(&(&item(&session, "minecraft:dirt")).into());
    for (state, expected) in [(Some(dirt), held), (None, ItemData::default())] {
        set_data(&session, 5, CARRIED, EntityMetadataValue::OptionalBlockState(state));
        let packets = session.take_sent::<MobEquipmentPacket>();
        assert_eq!(packets.len(), 1);
        assert_eq!((packets[0].container_id, packets[0].item.runtime_id), (0, expected.runtime_id));
        assert!(!packets[0].item.using_net_id, "only items in an inventory have one");
    }
}

#[tokio::test]
async fn piglins_and_pillagers_aim_with_every_crossbow() {
    let session = session().await;
    for (id, kind) in [(5, EntityType::Piglin), (6, EntityType::Pillager)] {
        let mob = spawn(&session, id, kind as i32);
        for (weapon, is_loaded) in [("crossbow", true), ("golden_sword", false)] {
            wear(&session, id, EquipmentSlotJava::MainHand, item(&session, &format!("minecraft:{weapon}")));
            if kind == EntityType::Pillager && !is_loaded {
                // Java only looks at crossbows, so it stays as it was
                continue;
            }
            let flags = [EntityFlag::Charged, EntityFlag::UsingItem].map(|flag| mob.base().get_flag(flag));
            assert_eq!(flags, [is_loaded; 2], "{kind:?} with {weapon}");
            let amount = mob.base().get_entity_data(entity_data_id::CHARGE_AMOUNT);
            assert_eq!(amount, Some(EntityDataValue::Byte(if is_loaded { i8::MAX } else { 0 })));
        }
    }
}

/// Bedrock aims with a loaded crossbow by itself.
#[tokio::test]
async fn only_the_crossbow_in_use_stops_its_animation() {
    const FLAGS: u8 = 8;
    let session = session().await;
    let skeleton = spawn(&session, 5, EntityType::Skeleton as i32);
    let mut crossbow = item(&session, "minecraft:crossbow");
    let ItemStackJava { item_id, data_components, .. } = item(&session, "minecraft:arrow");
    let arrow = DataComponentValue::ItemStackList(vec![ItemStackTemplate { item_id, count: 1, data_components }]);
    crossbow.data_components.put(DataComponentType::ChargedProjectiles, arrow);
    wear(&session, 5, EquipmentSlotJava::OffHand, crossbow);
    wear(&session, 5, EquipmentSlotJava::MainHand, item(&session, "minecraft:bow"));
    for (hand, is_shown) in [(0b01, true), (0b11, false)] {
        set_data(&session, 5, FLAGS, EntityMetadataValue::Byte(hand));
        assert_eq!(skeleton.base().get_flag(EntityFlag::UsingItem), is_shown);
    }
}

#[tokio::test]
async fn nothing_is_left_of_a_player_who_died() {
    let session = session().await;
    let player = session.player_entity();
    let base = player.base();
    let flags = base.flags();
    let cx = Cx::new(&session, player);
    cx.class().find::<PlayerClass>().unwrap().set_left_parrot(cx, Some(1));
    base.set_flag(EntityFlag::OnFire, true);
    base.set_flag(EntityFlag::PushTowardsClosestSpace, false);
    base.set_attribute_scale(2.0);
    base.set_entity_data(entity_data_id::MARK_VARIANT, EntityDataValue::Int(0));
    player.set_dimensions_from_pose(&session, Pose::Dying);
    session.take_sent::<RemoveEntityPacket>();

    player.reset_metadata(&session);
    assert_eq!(base.flags(), flags);
    assert_eq!((base.total_scale(), base.bounding_box_width(), base.bounding_box_height()), (1.0, 0.6, 1.8));
    assert_eq!(base.get_entity_data(entity_data_id::MARK_VARIANT), Some(EntityDataValue::Int(0xff)));
    assert_eq!(session.take_sent::<RemoveEntityPacket>().len(), 1, "the parrot");
}
