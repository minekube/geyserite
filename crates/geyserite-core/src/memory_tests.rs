//! How much memory the things take that every player has many of
//!
//! The numbers are what was asked of the allocator. Every test has a limit a bit above what it
//! takes now, so that something that is copied into every entity or item is noticed.

use std::sync::Arc;

use bytes::BytesMut;
use geyserite_protocol_java::data::{
    DataComponentType, DataComponentValue, DataComponents, Enchantment, EntityType, ItemEnchantments,
};
use geyserite_protocol_java::minecraft_codec::MINECRAFT_CODEC;
use geyserite_protocol_java::packet::RawPacket;
use geyserite_protocol_java::packets::clientbound::{
    ClientboundAddEntityPacket, ClientboundContainerSetContentPacket, ClientboundMoveEntityPosPacket,
    ClientboundRemoveEntitiesPacket, ClientboundSetEntityDataPacket, ClientboundSetEquipmentPacket,
    ClientboundUpdateAttributesPacket, EntityAttribute, EntityDelta, EntityMetadataEntry, EntityMetadataValue,
    EquipmentEntryJava, EquipmentSlotJava, ItemStackJava, ObjectData,
};
use geyserite_protocol_java::registry::MinecraftPacket;
use geyserite_protocol_java::ProtocolState;
use nbtx::Value;

use crate::entity::{Entity, NetworkEntity, SpawnContext, Vec3f, ENTITY_DEFINITIONS};
use crate::inventory::Inventory;
use crate::network::java_handler::JavaPacketHandler;
use crate::session::cache::EntityCache;
use crate::session::GeyserSession;
use crate::test_allocator::{allocations, heap_bytes, is_alone, kept, usually_kept};
use crate::translator::protocol::bedrock::player_auth_input::tests::spawn;
use crate::translator::protocol::java::inventory::container_set_content::JavaContainerSetContentTranslator;
use crate::translator::protocol::java::set_entity_data::JavaSetEntityDataTranslator;
use crate::translator::protocol::java::set_equipment::JavaSetEquipmentTranslator;
use crate::translator::PacketTranslator;

#[track_caller]
fn assert_at_most(what: &str, bytes: usize, limit: usize) {
    println!("{what}: {bytes} bytes");
    assert!(bytes <= limit, "{what} takes {bytes} bytes, which is more than {limit}");
}

/// Only tests keep the packets to the client
fn forget_sent(session: &GeyserSession) {
    *session.sent_packets.lock() = Vec::new();
}

async fn session() -> Arc<GeyserSession> {
    crate::registry::Registries::load();
    let session = GeyserSession::shared_for_test().await;
    // What waits for the network would count
    session.upstream().read().close();
    session
}

/// What one of many entities of a type takes, with all that the session keeps about it
fn bytes_of_entity(session: &GeyserSession, entity_type: EntityType, first_id: i32) -> usize {
    const COUNT: i32 = 1000;
    let spawn_all = |ids: std::ops::Range<i32>| {
        ids.for_each(|id| {
            spawn(session, id, entity_type, (8.5, 64.0, 8.5));
        });
    };
    // Whatever is loaded with the first one belongs to nobody
    spawn_all(first_id..first_id + 1);
    forget_sent(session);
    let bytes = kept(|| {
        spawn_all(first_id + 1..first_id + 1 + COUNT);
        forget_sent(session);
    });
    bytes / COUNT as usize
}

#[tokio::test]
async fn an_entity_is_small() {
    let session = session().await;
    assert_at_most("a zombie", bytes_of_entity(&session, EntityType::Zombie, 1_000), 500);
    assert_at_most("a cow", bytes_of_entity(&session, EntityType::Cow, 10_000), 540);
    assert_at_most("an armor stand", bytes_of_entity(&session, EntityType::ArmorStand, 20_000), 440);
    assert_at_most("an item", bytes_of_entity(&session, EntityType::Item, 30_000), 600);
}

/// Everybody in a world sees the same mobs.
#[tokio::test]
async fn the_name_of_a_mob_is_there_once() {
    let session = session().await;
    let set_names = |name: Option<&str>| {
        for entity_id in 1..=102 {
            let name = EntityMetadataValue::OptionalComponent(name.map(|name| format!("\"{name}\"")));
            let metadata = vec![EntityMetadataEntry { id: 2, value: name }];
            JavaSetEntityDataTranslator
                .translate(&session, received(ClientboundSetEntityDataPacket { entity_id, metadata }));
            forget_sent(&session);
        }
    };
    (1..=102).for_each(|id| {
        spawn(&session, id, EntityType::Zombie, (8.5, 64.0, 8.5));
    });
    // Twice, as the second of two equal mobs is the first one that shares
    set_names(Some("A mob with a name"));
    set_names(None);
    let bytes = usually_kept(|| set_names(Some("A mob with a name")), || set_names(None));
    assert_at_most("the name of one of 100 mobs", bytes / 100, 8);
}

/// A lobby has hundreds of these.
#[tokio::test]
async fn a_text_display_is_small() {
    let session = session().await;
    let empty = bytes_of_entity(&session, EntityType::TextDisplay, 1);
    let set_text = |id: i32| {
        let text = format!(r#"{{"text":"Line one of the text number {id}\nand a second one","color":"gold"}}"#);
        let metadata = vec![EntityMetadataEntry { id: 23, value: EntityMetadataValue::Component(text) }];
        JavaSetEntityDataTranslator
            .translate(&session, received(ClientboundSetEntityDataPacket { entity_id: id, metadata }));
        forget_sent(&session);
    };
    set_text(1);
    let text = kept(|| (2..=101).for_each(set_text)) / 100;
    assert!(text > 40, "the text is not there: {text}");
    assert_at_most("a text display", empty + text, 650);
}

/// Pictures are made of hundreds of these.
#[tokio::test]
async fn a_frame_with_a_map_is_small() {
    if !is_alone("memory_tests::a_frame_with_a_map_is_small") {
        return;
    }
    let session = session().await;
    let set_item = |id: i32, item: ItemStackJava| {
        let metadata = vec![EntityMetadataEntry { id: 9, value: EntityMetadataValue::ItemStack(item) }];
        JavaSetEntityDataTranslator
            .translate(&session, received(ClientboundSetEntityDataPacket { entity_id: id, metadata }));
        forget_sent(&session);
    };
    let set_map = |id: i32| {
        let mut components = DataComponents::new();
        components.put(DataComponentType::MapId, DataComponentValue::Int(id));
        set_item(id, ItemStackJava { item_id: 1, count: 1, data_components: components });
    };
    let clear = || (1..=100).for_each(|id| set_item(id, ItemStackJava::empty()));
    for id in 1..=101 {
        spawn(&session, id, EntityType::ItemFrame, (f64::from(id) + 0.5, 64.0, 8.5));
    }
    set_map(101);
    let bytes = usually_kept(|| (1..=100).for_each(set_map), clear);
    // Up to 7 bytes more if other tests have made the table for components larger
    assert_at_most("a map in a frame", bytes / 100, 120);
}

fn compound<const N: usize>(entries: [(&str, Value); N]) -> Value {
    Value::Compound(entries.into_iter().map(|(name, value)| (name.to_owned(), value)).collect())
}

/// An item as plugins make them. Those with another number have another name.
fn plugin_item(number: usize, with_data: bool) -> ItemStackJava {
    let mut components = DataComponents::new();
    let line = |text: String| format!(r#"{{"text":"{text}","color":"gray","italic":false}}"#);
    components.set_custom_name(line(format!("Sword of the {number}th Dragon")));
    let lore = (0..10).map(|index| line(format!("A line that tells something about it, {index}"))).collect();
    components.put(DataComponentType::Lore, DataComponentValue::StringList(lore));
    if with_data {
        let enchantments = [(13, 5), (20, 2), (22, 3), (39, 1)].map(|(id, level)| Enchantment { id, level });
        components.set_enchantments(ItemEnchantments { enchantments: enchantments.into() });
        let values = compound([
            ("items:id", Value::String("dragon_sword".into())),
            ("items:revision", Value::Int(7)),
            ("items:soulbound", Value::Byte(1)),
            ("items:owner", Value::IntArray(vec![1, 2, 3, 4])),
            (
                "items:stats",
                compound([
                    ("damage", Value::Double(12.5)),
                    ("speed", Value::Double(1.6)),
                    ("critical", Value::Double(0.25)),
                    ("level", Value::Int(30)),
                ]),
            ),
            ("items:gems", Value::List(vec![Value::String("ruby".into()), Value::String("opal".into())])),
        ]);
        components.put(
            DataComponentType::CustomData,
            DataComponentValue::Nbt((&compound([("PublicBukkitValues", values)])).into()),
        );
    }
    ItemStackJava { item_id: 1, count: 1, data_components: components }
}

/// The packet as it comes from the server
fn received<P: MinecraftPacket>(packet: P) -> P {
    let mut buf = BytesMut::new();
    packet.serialize(&mut buf);
    P::deserialize(&mut buf.freeze()).unwrap()
}

#[tokio::test]
async fn equipment_is_small() {
    let session = session().await;
    use EquipmentSlotJava::{Boots, Chestplate, Helmet, Leggings, MainHand};
    let equip = |id: i32, with_components: bool| {
        let equipment =
            [MainHand, Boots, Leggings, Chestplate, Helmet].into_iter().enumerate().map(|(number, slot)| {
                let item = if with_components {
                    plugin_item(number, true)
                } else {
                    ItemStackJava { item_id: 1, count: 1, ..ItemStackJava::empty() }
                };
                EquipmentEntryJava { slot, item }
            });
        let packet = ClientboundSetEquipmentPacket { entity_id: id, equipment: equipment.collect() };
        JavaSetEquipmentTranslator.translate(&session, received(packet));
        forget_sent(&session);
    };
    for id in 1..=202 {
        spawn(&session, id, EntityType::Zombie, (8.5, 64.0, 8.5));
    }
    equip(201, false);
    equip(202, true);
    let plain = kept(|| (1..=100).for_each(|id| equip(id, false)));
    assert_at_most("five items without components on an entity", plain / 100, 300);
    let equal = kept(|| (101..=200).for_each(|id| equip(id, true)));
    assert_at_most("five equal items with components on an entity", equal / 100, 300);
}

#[tokio::test]
async fn an_inventory_is_small() {
    if !is_alone("memory_tests::an_inventory_is_small") {
        return;
    }
    let session = session().await;
    let fill = |items: Vec<ItemStackJava>| {
        let packet = ClientboundContainerSetContentPacket {
            container_id: 0,
            state_id: 1,
            items,
            carried_item: ItemStackJava::empty(),
        };
        JavaContainerSetContentTranslator.translate(&session, received(packet));
        forget_sent(&session);
    };
    let empty = vec![ItemStackJava::empty(); 46];
    let full = |with_data| {
        let mut items = empty.clone();
        for (number, item) in items[5..].iter_mut().enumerate() {
            *item = plugin_item(number, with_data);
        }
        items
    };
    let clear = || fill(empty.clone());
    fill(full(true));
    clear();
    let bytes = usually_kept(|| fill(full(false)), clear);
    assert_at_most("41 items with a name and lore", bytes, 55_000);
    let bytes = usually_kept(|| fill(full(true)), clear);
    assert_at_most("41 items with a name, lore, enchantments and custom data", bytes, 66_000);
    let wait = || (0..2).for_each(|_| session.store_old_items());
    let bytes = usually_kept(|| (fill(full(true)), wait()).1, clear);
    assert_at_most("41 such items that didn't change for a while", bytes, 46_000);
    let to_file = || assert_eq!(session.player_inventory().read().inventory().move_components_to_file(), 41);
    let bytes = usually_kept(|| (fill(full(true)), wait(), to_file()).2, clear);
    assert_at_most("41 such items in a small container", bytes, 4_000);
    // The session does it on its own, within two seconds
    fill(full(true));
    (0..40).for_each(|_| session.tick());
    to_file();

    let mut chest = None;
    let bytes = kept(|| chest = Some(Inventory::new(1, 54, None)));
    assert_at_most("an empty inventory of 54 slots", bytes + size_of::<Inventory>(), 3_200);
}

/// The table of shared components only knows them weakly. That must not keep what is in them.
#[test]
fn items_that_nobody_has_leave_nothing_behind() {
    if !is_alone("memory_tests::items_that_nobody_has_leave_nothing_behind") {
        return;
    }
    let next = std::cell::Cell::new(10_000);
    // Other ones each time, as a table that keeps them only grows with those that it doesn't know
    let drop_items = || (0..1000).for_each(|_| drop(received_item(next.replace(next.get() + 1))));
    let bytes = usually_kept(drop_items, || {});
    assert_at_most("1000 different items that are gone", bytes, 10_000);
}

fn received_item(number: usize) -> ItemStackJava {
    let equipment = vec![EquipmentEntryJava { slot: EquipmentSlotJava::Helmet, item: plugin_item(number, true) }];
    received(ClientboundSetEquipmentPacket { entity_id: 1, equipment }).equipment.remove(0).item
}

#[tokio::test]
async fn players_with_different_items_leave_nothing_behind() {
    const PLAYERS: usize = 100;
    drop(session().await);
    let (mut with_players, mut without) = ([0; 2], [0; 2]);
    // First with empty inventories, to know what the sessions themselves need and leave
    for (round, items) in [0, 36].into_iter().enumerate() {
        let before = heap_bytes();
        let mut sessions = Vec::new();
        for player in 0..PLAYERS {
            let session = session().await;
            for slot in 0..items {
                let item = session.item_from_java(&received_item(100_000 + player * 100 + slot));
                session.player_inventory().write().set_item(9 + slot, item);
            }
            sessions.push(session);
        }
        with_players[round] = heap_bytes() - before;
        let living: Vec<_> = sessions.iter().map(Arc::downgrade).collect();
        drop(sessions);
        for _ in 0..200 {
            if living.iter().all(|session| session.strong_count() == 0) {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        assert!(living.iter().all(|session| session.strong_count() == 0));
        drop(living);
        without[round] = heap_bytes() - before;
    }
    let (items, left) = (with_players[1] - with_players[0], without[1] - without[0]);
    println!("the items of 100 players: {items} bytes, and {left} once they are gone");
    assert!(items > 4_000_000, "they have different items: {items}");
    assert!(left < 100_000, "{left} bytes of the items are still there");
}

fn raw<P: MinecraftPacket>(packet: P) -> RawPacket {
    let codec = MINECRAFT_CODEC.get_registry(ProtocolState::Game).expect("the packets of the game");
    let id = codec.get_clientbound_id::<P>().expect("a packet of the server");
    let mut data = BytesMut::new();
    packet.serialize(&mut data);
    RawPacket::new(id, data.freeze())
}

/// What a server sends about a mob that comes into view, walks a bit and goes, by the step
fn life_of_a_mob(entity_id: i32) -> [(&'static str, Vec<RawPacket>); 6] {
    let spawn = ClientboundAddEntityPacket {
        entity_id,
        uuid: uuid::Uuid::from_u128(entity_id as u128),
        entity_type: EntityType::Zombie as i32,
        x: 8.5,
        y: 64.0,
        z: 8.5,
        velocity_x: 0.0,
        velocity_y: 0.0,
        velocity_z: 0.0,
        pitch: 0.0,
        yaw: 90.0,
        head_yaw: 90.0,
        data: ObjectData::None,
    };
    let data = |id, value| EntityMetadataEntry { id, value };
    let metadata = |metadata| raw(ClientboundSetEntityDataPacket { entity_id, metadata });
    let attributes = [(0, 0.08), (18, 20.0), (21, 0.23)];
    let attributes =
        attributes.map(|(attribute_id, value)| EntityAttribute { attribute_id, value, modifiers: Vec::new() });
    let item =
        |slot| EquipmentEntryJava { slot, item: ItemStackJava { item_id: 1, count: 1, ..ItemStackJava::empty() } };
    let equipment = vec![item(EquipmentSlotJava::MainHand), item(EquipmentSlotJava::Helmet)];
    let delta = || EntityDelta::Move([400, 0, 400]);
    [
        ("spawn", vec![raw(spawn)]),
        (
            "metadata",
            vec![
                metadata(vec![data(9, EntityMetadataValue::Float(20.0)), data(15, EntityMetadataValue::Byte(0))]),
                metadata(vec![data(0, EntityMetadataValue::Byte(1))]),
            ],
        ),
        ("attributes", vec![raw(ClientboundUpdateAttributesPacket { entity_id, attributes: attributes.into() })]),
        ("equipment", vec![raw(ClientboundSetEquipmentPacket { entity_id, equipment })]),
        (
            "ten steps",
            (0..10)
                .map(|_| raw(ClientboundMoveEntityPosPacket { entity_id, delta: delta(), on_ground: true }))
                .collect(),
        ),
        ("removal", vec![raw(ClientboundRemoveEntitiesPacket { entity_ids: vec![entity_id] })]),
    ]
}

/// What is only there for a moment decides how much the allocator keeps around the rest.
#[tokio::test]
async fn a_mob_that_comes_and_goes_allocates_little() {
    // Other tests listen to spawned mobs, for which the list of the handlers is copied each time
    if !is_alone("memory_tests::a_mob_that_comes_and_goes_allocates_little") {
        return;
    }
    let session = session().await;
    session.player_entity().base().set_valid(true);
    let java = JavaPacketHandler::new(session.clone());
    let mut steps = std::collections::BTreeMap::<_, usize>::new();
    for entity_id in 1..=200 {
        for (step, packets) in life_of_a_mob(entity_id) {
            let count = allocations(|| packets.into_iter().for_each(|packet| java.handle_packet(packet)));
            // The first ones load what stays
            if entity_id > 100 {
                *steps.entry(step).or_default() += count;
            }
            forget_sent(&session);
        }
    }
    println!("allocations of a mob: {:?}", steps.iter().map(|(step, count)| (step, count / 100)).collect::<Vec<_>>());
    // About 25 of them are the copies of the packets that only tests keep
    let all = steps.values().sum::<usize>() / 100;
    assert!(all <= 78, "{all} allocations for a mob");
}

/// What of an entity isn't data that others can have as well
#[tokio::test]
async fn the_object_of_an_entity_and_its_place_are_small() {
    let network = size_of::<NetworkEntity>() + 16;
    // The first one who asks loads all definitions, which must not count
    let zombie = ENTITY_DEFINITIONS.get(EntityType::Zombie).unwrap();
    #[expect(clippy::mem_forget, reason = "so that it is still there afterwards")]
    let class = kept(|| std::mem::forget((zombie.class)()));
    println!("a zombie: {network} bytes and {class} for its class");
    // The next smaller size of the allocator is 224, which needs the shared entity data
    assert!(network <= 256 && class <= 64, "{network} and {class}");

    let session = session().await;
    let entities: Vec<Arc<dyn Entity>> = (0..129)
        .map(|java_id| {
            let context = SpawnContext::new(ENTITY_DEFINITIONS.get(EntityType::Zombie).unwrap(), Vec3f::zero());
            NetworkEntity::new(&session, SpawnContext { java_id, ..context }) as Arc<dyn Entity>
        })
        .collect();
    let cache = EntityCache::new();
    let bytes = kept(|| entities.iter().for_each(|entity| assert!(cache.cache_entity(entity.clone()))));
    assert_at_most("the place of an entity among 129", bytes / 129, 55);
}
