//! The inventory of a horse, llama, camel or nautilus
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/inventory/JavaMountScreenOpenTranslator.java

use std::sync::Arc;

use bedrock_protocol_rs::packet::{ContainerType, UpdateEquipPacket};
pub use geyserite_protocol_java::packets::ClientboundMountScreenOpenPacket;
use nbtx::Value;

use crate::entity::class::living::{CamelEntity, ChestedHorseEntity, LlamaEntity, NautilusEntity, SkeletonHorseEntity};
use crate::entity::{Entity, EntityFlag};
use crate::inventory::{Inventory, InventoryHolder, InventoryHolderRef};
use crate::session::GeyserSession;
use crate::translator::inventory::mount::{self, MountTranslator};
use crate::translator::PacketTranslator;
use crate::util::inventory_utils;
use crate::util::nbt_map::Compound;

const SADDLE: &str = "minecraft:saddle";
const CARPET: &str = "minecraft:carpet";
const HORSE_ARMORS: [&str; 6] = [
    "minecraft:horsearmorleather",
    "minecraft:horsearmoriron",
    "minecraft:horsearmorgold",
    "minecraft:horsearmordiamond",
    "minecraft:copper_horse_armor",
    "minecraft:netherite_horse_armor",
];
const NAUTILUS_ARMORS: [&str; 5] = [
    "minecraft:copper_nautilus_armor",
    "minecraft:iron_nautilus_armor",
    "minecraft:golden_nautilus_armor",
    "minecraft:diamond_nautilus_armor",
    "minecraft:netherite_nautilus_armor",
];

pub struct JavaMountScreenOpenTranslator;

impl PacketTranslator<ClientboundMountScreenOpenPacket> for JavaMountScreenOpenTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundMountScreenOpenPacket) {
        let Some(entity) = session.entity_cache().read().get_entity_by_java_id(packet.entity_id) else { return };

        let (size, translator, slots) = layout(entity.as_ref());
        // Tells the client what the slots look like while they are empty
        let tag = Value::Compound(Compound::from([("slots".to_string(), Value::List(slots))]));
        let tag = match nbtx::to_net_bytes(&tag) {
            Ok(tag) => tag,
            Err(error) => {
                tracing::error!("Can't open the inventory of entity {}: {error}", packet.entity_id);
                return;
            }
        };
        session.send_packet(&UpdateEquipPacket {
            window_id: packet.container_id as u8,
            window_type: ContainerType::Horse.id() as u8,
            // Not needed, and not sent by Java either
            size: 0,
            unique_entity_id: entity.geyser_id() as i64,
            tag,
        });

        let title = entity.base().nametag();
        let mut inventory = Inventory::with_title(packet.container_id, size as usize, None, title);
        session.avoid_used_bedrock_id(&mut inventory);
        // Not in the registry, as there is no container type for mounts
        let holder = Arc::new(InventoryHolder::new(inventory, Arc::new(translator)));
        inventory_utils::open_inventory(session, &InventoryHolderRef::Container(holder));
    }
}

/// How many slots there are, and which of them are for the equipment
fn layout(entity: &dyn Entity) -> (i32, MountTranslator, Vec<Value>) {
    /// The server doesn't count the slot for the armor since 1.20.5, but still uses it
    const EQUIPMENT_SLOTS: i32 = 2;
    let class = entity.class();
    let size = |chest: i32| {
        EQUIPMENT_SLOTS + if entity.base().get_flag(EntityFlag::Chested) { chest } else { 0 }
    };
    if let Some(llama) = class.find::<LlamaEntity>() {
        let size = size(llama.strength() * 3);
        return (size, mount::llama(size), vec![slot(1, CARPET, &[CARPET])]);
    }
    let saddle = slot(0, SADDLE, &[SADDLE]);
    // Camels have an invisible slot for armor, and need the same special handling as donkeys
    if class.is::<ChestedHorseEntity>() || class.is::<CamelEntity>() {
        let size = size(15);
        return (size, mount::donkey(size), vec![saddle]);
    }
    let mut slots = vec![saddle];
    if class.is::<NautilusEntity>() {
        slots.push(slot(1, "minecraft:nautilusarmor", &NAUTILUS_ARMORS));
    } else if !class.is::<SkeletonHorseEntity>() {
        slots.push(slot(1, "minecraft:horsearmoriron", &HORSE_ARMORS));
    }
    (EQUIPMENT_SLOTS, mount::horse(EQUIPMENT_SLOTS), slots)
}

fn slot(number: i32, icon: &str, accepted: &[&str]) -> Value {
    let item = |name: &str| {
        Value::Compound(Compound::from([
            ("Aux".to_string(), Value::Short(i16::MAX)),
            ("Name".to_string(), Value::String(name.to_string())),
        ]))
    };
    let accepted = accepted
        .iter()
        .map(|name| Value::Compound(Compound::from([("slotItem".to_string(), item(name))])))
        .collect();
    Value::Compound(Compound::from([
        ("acceptedItems".to_string(), Value::List(accepted)),
        ("item".to_string(), item(icon)),
        ("slotNumber".to_string(), Value::Int(number)),
    ]))
}
