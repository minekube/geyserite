//! How much memory the things take that every player has many of
//!
//! The numbers are what was asked of the allocator. Every test has a limit a bit above what it
//! takes now, so that something that is copied into every entity or item is noticed.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::Arc;

use bytes::BytesMut;
use geyserite_protocol_java::data::{
    DataComponentType, DataComponentValue, DataComponents, Enchantment, EntityType, ItemEnchantments,
};
use geyserite_protocol_java::registry::MinecraftPacket;
use geyserite_protocol_java::packets::clientbound::{
    ClientboundContainerSetContentPacket, ClientboundSetEntityDataPacket, ClientboundSetEquipmentPacket,
    EntityMetadataEntry, EntityMetadataValue, EquipmentEntryJava, EquipmentSlotJava, ItemStackJava,
};
use nbtx::Value;

use crate::inventory::Inventory;
use crate::session::GeyserSession;
use crate::translator::protocol::bedrock::player_auth_input::tests::spawn;
use crate::translator::protocol::java::inventory::container_set_content::JavaContainerSetContentTranslator;
use crate::translator::protocol::java::set_entity_data::JavaSetEntityDataTranslator;
use crate::translator::protocol::java::set_equipment::JavaSetEquipmentTranslator;
use crate::translator::PacketTranslator;

struct CountingAllocator;

thread_local! {
    static ALLOCATIONS: Cell<usize> = const { Cell::new(0) };
    static BYTES: Cell<isize> = const { Cell::new(0) };
}

// SAFETY: everything is left to the allocator of the system
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let _ = ALLOCATIONS.try_with(|allocations| allocations.set(allocations.get() + 1));
        let _ = BYTES.try_with(|bytes| bytes.set(bytes.get() + layout.size() as isize));
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        let _ = BYTES.try_with(|bytes| bytes.set(bytes.get() - layout.size() as isize));
        unsafe { System.dealloc(pointer, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

/// How often this thread asked for memory
pub(crate) fn allocations(code: impl FnOnce()) -> usize {
    let before = ALLOCATIONS.get();
    code();
    ALLOCATIONS.get() - before
}

/// How many bytes are still in use after this
fn kept(code: impl FnOnce()) -> usize {
    let before = BYTES.get();
    code();
    usize::try_from(BYTES.get() - before).expect("nothing from before is freed")
}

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
    let spawn_all = |ids: std::ops::Range<i32>| ids.for_each(|id| {
        spawn(session, id, entity_type, (8.5, 64.0, 8.5));
    });
    // Whatever is loaded with the first one belongs to nobody
    spawn_all(first_id..first_id + 1);
    forget_sent(&session);
    let bytes = kept(|| {
        spawn_all(first_id + 1..first_id + 1 + COUNT);
        forget_sent(&session);
    });
    bytes / COUNT as usize
}

#[tokio::test]
async fn an_entity_is_small() {
    let session = session().await;
    assert_at_most("a zombie", bytes_of_entity(&session, EntityType::Zombie, 1_000), 650);
    assert_at_most("a cow", bytes_of_entity(&session, EntityType::Cow, 10_000), 690);
    assert_at_most("an armor stand", bytes_of_entity(&session, EntityType::ArmorStand, 20_000), 590);
    assert_at_most("an item", bytes_of_entity(&session, EntityType::Item, 30_000), 830);
}

/// Pictures are made of hundreds of these.
#[tokio::test]
async fn a_frame_with_a_map_is_small() {
    let session = session().await;
    let set_map = |id: i32| {
        let mut components = DataComponents::new();
        components.put(DataComponentType::MapId, DataComponentValue::Int(id));
        let map = ItemStackJava { item_id: 1, count: 1, data_components: components };
        let metadata = vec![EntityMetadataEntry { id: 9, value: EntityMetadataValue::ItemStack(map) }];
        JavaSetEntityDataTranslator.translate(&session, received(ClientboundSetEntityDataPacket { entity_id: id, metadata }));
        forget_sent(&session);
    };
    for id in 1..=101 {
        spawn(&session, id, EntityType::ItemFrame, (f64::from(id) + 0.5, 64.0, 8.5));
    }
    set_map(101);
    let bytes = kept(|| (1..=100).for_each(set_map));
    assert_at_most("a map in a frame", bytes / 100, 130);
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
            ("items:stats", compound([
                ("damage", Value::Double(12.5)),
                ("speed", Value::Double(1.6)),
                ("critical", Value::Double(0.25)),
                ("level", Value::Int(30)),
            ])),
            ("items:gems", Value::List(vec![Value::String("ruby".into()), Value::String("opal".into())])),
        ]);
        components.put(DataComponentType::CustomData, DataComponentValue::Nbt(Box::new(compound([("PublicBukkitValues", values)]))));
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
        let equipment = [MainHand, Boots, Leggings, Chestplate, Helmet].into_iter().enumerate().map(|(number, slot)| {
            let item = if with_components { plugin_item(number, true) } else { ItemStackJava { item_id: 1, count: 1, ..ItemStackJava::empty() } };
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
    fill(full(true));
    fill(empty.clone());
    let bytes = kept(|| fill(full(false)));
    fill(empty.clone());
    assert_at_most("41 items with a name and lore", bytes, 55_000);
    let bytes = kept(|| fill(full(true)));
    assert_at_most("41 items with a name, lore, enchantments and custom data", bytes, 148_000);

    let mut chest = None;
    let bytes = kept(|| chest = Some(Inventory::new(1, 54, None)));
    assert_at_most("an empty inventory of 54 slots", bytes + size_of::<Inventory>(), 3_200);
}
