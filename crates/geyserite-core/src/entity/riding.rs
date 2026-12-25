//! Where an entity sits on its vehicle, which Bedrock doesn't know by itself
//!
//! Ported from: org/geysermc/geyser/util/EntityUtils.java

use bedrock_protocol_rs::types::{entity_data_id, EntityDataValue};

use super::boat::BoatVariant;
use super::player::PLAYER_OFFSET;
use super::{send_dirty_entity_data, Entity, EntityFlag, JavaEntityType as T, ENTITY_DEFINITIONS};
use crate::session::GeyserSession;

const CAMEL_SITTING_HEIGHT_DIFFERENCE: f32 = 1.43;
/// The seats of a happy ghast: in front, right, behind and left
const GHAST_SEATS: [(f32, f32); 4] = [(0.0, 1.7), (-1.7, 0.0), (0.0, -1.7), (1.7, 0.0)];

fn is_minecart(kind: T) -> bool {
    matches!(
        kind,
        T::Minecart | T::HopperMinecart | T::TntMinecart | T::ChestMinecart | T::FurnaceMinecart
            | T::SpawnerMinecart | T::CommandBlockMinecart
    )
}

fn is_boat(kind: T) -> bool {
    matches!(kind, T::Boat | T::ChestBoat)
}

/// Whether it's an `AnimalEntity` in Java Geyser
fn is_animal(kind: T) -> bool {
    kind.is_horse_like()
        || kind.is_nautilus()
        || matches!(
            kind,
            T::Armadillo | T::Axolotl | T::Bee | T::Cat | T::Chicken | T::Cow | T::Fox | T::Frog
                | T::Goat | T::HappyGhast | T::Hoglin | T::Mooshroom | T::Ocelot | T::Panda
                | T::Parrot | T::Pig | T::PolarBear | T::Rabbit | T::Sheep | T::Sniffer
                | T::Strider | T::Turtle | T::Wolf
        )
}

fn definition_height(kind: T) -> f32 {
    ENTITY_DEFINITIONS.get(kind).map_or(0.0, |definition| definition.height)
}

/// How high passengers sit on it
fn seat_height(mount: &dyn Entity, kind: T) -> f32 {
    let is_raft = mount.boat().is_some_and(|boat| boat.variant() == BoatVariant::Bamboo);
    if is_boat(kind) {
        return if is_raft { 0.25 } else { -0.1 };
    }
    let is_baby = mount.base().get_flag(EntityFlag::Baby);
    let height = mount.base().bounding_box_height();
    match kind {
        T::Camel => height - if is_baby { 0.35 } else { 0.6 },
        T::CaveSpider | T::Chicken | T::Spider => height * 0.5,
        T::Donkey | T::Mule => height * 0.75 - 0.25,
        T::TraderLlama | T::Llama => height * 0.6,
        _ if is_minecart(kind) => 0.0,
        T::Hoglin | T::Zoglin => height - if is_baby { 0.2 } else { 0.15 },
        T::Piglin => height * 0.92,
        T::Phantom => height * 0.35,
        T::Player => height,
        T::Ravager => 2.1,
        T::SkeletonHorse => height * 0.75 - 0.1875,
        T::Sniffer => 1.8,
        T::Strider => height - 0.19,
        _ => height * 0.75,
    }
}

/// How much higher than others this passenger sits
fn passenger_height(passenger: &dyn Entity, kind: T, mount: &dyn Entity, mount_kind: T) -> f32 {
    let is_baby = passenger.base().get_flag(EntityFlag::Baby);
    match kind {
        T::Allay | T::Vex => 0.4,
        T::Skeleton | T::Stray | T::WitherSkeleton => -0.6,
        // A marker has no size
        T::ArmorStand if passenger.base().bounding_box_height() == 0.0 => 0.0,
        T::ArmorStand | T::Endermite | T::Silverfish => 0.1,
        T::Piglin | T::PiglinBrute | T::ZombifiedPiglin => if is_baby { -0.05 } else { -0.45 },
        T::Drowned | T::Husk | T::ZombieVillager | T::Zombie => if is_baby { 0.0 } else { -0.45 },
        T::Evoker | T::Illusioner | T::Pillager | T::Ravager | T::Vindicator | T::Witch => -0.45,
        T::Player => -0.35,
        T::Shulker if is_boat(mount_kind) || mount_kind == T::Minecart => {
            0.1875 - seat_height(mount, mount_kind)
        }
        _ if is_animal(kind) => 0.14,
        _ => 0.0,
    }
}

fn seat_offset(
    passenger: &dyn Entity,
    mount: &dyn Entity,
    index: usize,
    passengers: usize,
) -> (f32, f32, f32) {
    let kind = passenger.java_entity_type().unwrap_or(T::Player);
    let mount_kind = mount.java_entity_type().unwrap_or(T::Player);
    let is_rider = index == 0;
    let is_animal = is_animal(kind);
    let (mut x, mut z) = (0.0, 0.0);
    // Without it, players sit in the floor
    let mut y = seat_height(mount, mount_kind)
        + passenger_height(passenger, kind, mount, mount_kind);

    match mount_kind {
        T::Camel => {
            z = if passengers > 1 && !is_rider { -0.7 } else { 0.5 };
            if passengers > 1 && is_animal {
                z += 0.2;
            }
            if mount.base().get_flag(EntityFlag::Sitting) {
                let is_baby = mount.base().get_flag(EntityFlag::Baby);
                y += CAMEL_SITTING_HEIGHT_DIFFERENCE * if is_baby { 0.5 } else { 1.0 };
            }
        }
        T::Chicken => z = -0.1,
        T::TraderLlama | T::Llama => z = -0.3,
        T::HappyGhast => {
            (x, z) = GHAST_SEATS[index.min(GHAST_SEATS.len() - 1)];
            y = 3.4;
        }
        T::ChestBoat => x = 0.15,
        // Otherwise they sit on top of each other
        T::Boat if passengers > 1 => {
            x = if is_rider { 0.2 } else { -0.6 };
            if is_animal {
                x += 0.2;
            }
        }
        _ => {}
    }

    // The positions of these are not at the feet on Bedrock
    if mount_kind == T::Player {
        y -= PLAYER_OFFSET;
    }
    if kind == T::Player {
        y += PLAYER_OFFSET;
    }
    if is_minecart(mount_kind) || is_boat(mount_kind) {
        y -= definition_height(mount_kind) * 0.5;
    }
    if is_minecart(kind) || is_boat(kind) || kind == T::Shulker {
        y += definition_height(kind) * 0.5;
    }
    if kind == T::FallingBlock {
        y += 0.995;
    }
    if mount_kind == T::ArmorStand {
        y -= mount.bedrock_offset();
    }
    (x, y, z)
}

fn set_seat(session: &GeyserSession, passenger: &dyn Entity, (x, y, z): (f32, f32, f32)) {
    let base = passenger.base();
    base.set_entity_data(entity_data_id::SEAT_OFFSET, EntityDataValue::Vector3f(x, y, z));
    let player = session.player_entity();
    if passenger.geyser_id() == player.geyser_id() {
        player.set_riding_in_front(x > 0.0);
    }
}

/// Boats don't let the rider look behind them
fn lock_rotation(passenger: &dyn Entity, is_locked: bool) {
    let base = passenger.base();
    let (lock, degrees, offset) = if is_locked { (1, 90.0, -90.0) } else { (0, 0.0, 0.0) };
    base.set_entity_data(entity_data_id::SEAT_LOCK_RIDER_ROTATION, EntityDataValue::Byte(lock));
    base.set_entity_data(
        entity_data_id::SEAT_LOCK_RIDER_ROTATION_DEGREES,
        EntityDataValue::Float(degrees),
    );
    base.set_entity_data(entity_data_id::SEAT_HAS_ROTATION, EntityDataValue::Byte(lock));
    base.set_entity_data(
        entity_data_id::SEAT_ROTATION_OFFSET_DEGREES,
        EntityDataValue::Float(offset),
    );
}

pub fn sit_down(
    session: &GeyserSession,
    passenger: &dyn Entity,
    mount: &dyn Entity,
    index: usize,
    passengers: usize,
) {
    lock_rotation(passenger, mount.java_entity_type().is_some_and(is_boat));
    passenger.base().set_flag(EntityFlag::Riding, true);
    set_seat(session, passenger, seat_offset(passenger, mount, index, passengers));
    send_dirty_entity_data(session, passenger);
}

pub fn stand_up(session: &GeyserSession, passenger: &dyn Entity) {
    lock_rotation(passenger, false);
    passenger.base().set_flag(EntityFlag::Riding, false);
    send_dirty_entity_data(session, passenger);
}

/// The vehicle has a different size now
pub fn update_seats(session: &GeyserSession, mount: &dyn Entity) {
    let passengers = mount.base().passengers();
    for (index, id) in passengers.iter().enumerate() {
        let player = session.player_entity();
        let cached = session.entity_cache().read().get_entity_by_geyser_id(*id);
        let passenger: &dyn Entity = match &cached {
            _ if *id == player.geyser_id() => player,
            Some(passenger) => passenger.as_ref(),
            None => continue,
        };
        set_seat(session, passenger, seat_offset(passenger, mount, index, passengers.len()));
        send_dirty_entity_data(session, passenger);
    }
}
