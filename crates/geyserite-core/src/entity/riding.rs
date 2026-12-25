//! Where an entity sits on its vehicle, which Bedrock doesn't know by itself
//!
//! Ported from: org/geysermc/geyser/util/EntityUtils.java

use bedrock_protocol_rs::types::{entity_data_id, EntityDataValue};

use super::class::living::{AnimalEntity, ArmorStandEntity};
use super::class::vehicle::{BoatEntity, ChestBoatEntity, MinecartEntity};
use super::class::{Cx, TextDisplayEntity};
use super::player::PLAYER_OFFSET;
use super::{Entity, EntityFlag, JavaEntityType as T, Vec3f};
use crate::session::GeyserSession;

/// How much lower a camel is that sits
pub const CAMEL_SITTING_HEIGHT_DIFFERENCE: f32 = 1.43;
/// The seats of a happy ghast: in front, right, behind and left
const GHAST_SEATS: [(f32, f32); 4] = [(0.0, 1.7), (-1.7, 0.0), (0.0, -1.7), (1.7, 0.0)];
/// How high a line of a text display is
const LINE_HEIGHT: f32 = 0.1414;

/// How high passengers sit on it
fn seat_height(mount: Cx) -> f32 {
    let height = mount.class().bounding_box_height(mount);
    let is_baby = mount.flag(EntityFlag::Baby);
    match mount.java_type() {
        T::BambooRaft | T::BambooChestRaft => 0.25,
        _ if mount.class().is::<BoatEntity>() => -0.1,
        _ if mount.class().is::<MinecartEntity>() => 0.0,
        T::Camel => height - if is_baby { 0.35 } else { 0.6 },
        T::CaveSpider | T::Chicken | T::Spider => height * 0.5,
        T::Donkey | T::Mule => height * 0.75 - 0.25,
        T::TraderLlama | T::Llama => height * 0.6,
        T::Hoglin | T::Zoglin => height - if is_baby { 0.2 } else { 0.15 },
        T::Piglin => height * 0.92,
        T::Phantom => height * 0.35,
        T::Player | T::Mannequin => height,
        T::Ravager => 2.1,
        T::SkeletonHorse => height * 0.75 - 0.1875,
        T::Sniffer => 1.8,
        T::Strider => height - 0.19,
        _ => height * 0.75,
    }
}

/// How much higher than others this passenger sits
fn passenger_height(passenger: Cx, mount: Cx) -> f32 {
    let is_baby = passenger.flag(EntityFlag::Baby);
    match passenger.java_type() {
        T::Allay | T::Vex => 0.4,
        T::Skeleton | T::Stray | T::WitherSkeleton => -0.6,
        T::ArmorStand => {
            let is_marker = passenger.class().find().is_some_and(ArmorStandEntity::is_marker);
            if is_marker { 0.0 } else { 0.1 }
        }
        T::Endermite | T::Silverfish => 0.1,
        T::Piglin | T::PiglinBrute | T::ZombifiedPiglin => if is_baby { -0.05 } else { -0.45 },
        T::Drowned | T::Husk | T::ZombieVillager | T::Zombie => if is_baby { 0.0 } else { -0.45 },
        T::Evoker | T::Illusioner | T::Pillager | T::Ravager | T::Vindicator | T::Witch => -0.45,
        T::Player => -0.35,
        T::Shulker if mount.class().is::<BoatEntity>() || mount.java_type() == T::Minecart => {
            0.1875 - seat_height(mount)
        }
        _ if passenger.class().is::<AnimalEntity>() => 0.14,
        _ => 0.0,
    }
}

fn seat_offset(passenger: Cx, mount: Cx, index: usize, passengers: usize) -> Vec3f {
    let is_rider = index == 0;
    let is_animal = passenger.class().is::<AnimalEntity>();
    let text = passenger.class().find::<TextDisplayEntity>();
    let (mut x, mut z) = (0.0, 0.0);
    // Without it, players sit in the floor
    let mut y = seat_height(mount) + passenger_height(passenger, mount);

    match mount.java_type() {
        T::Camel => {
            z = if passengers > 1 && !is_rider { -0.7 } else { 0.5 };
            if passengers > 1 && is_animal {
                z += 0.2;
            }
            if mount.flag(EntityFlag::Sitting) {
                let is_baby = mount.flag(EntityFlag::Baby);
                y += CAMEL_SITTING_HEIGHT_DIFFERENCE * if is_baby { 0.5 } else { 1.0 };
            }
        }
        T::Chicken => z = -0.1,
        T::TraderLlama | T::Llama => z = -0.3,
        T::TextDisplay => if let Some(text) = text {
            let translation = text.translation();
            (x, y, z) = (translation.x, translation.y + 0.2, translation.z);
        },
        T::Player => if let Some(text) = text.filter(|text| text.line_count() != 0) {
            let translation = text.translation();
            (x, z) = (translation.x, translation.z);
            y += translation.y + LINE_HEIGHT * text.line_count() as f32;
        },
        T::HappyGhast => {
            (x, z) = GHAST_SEATS[index.min(GHAST_SEATS.len() - 1)];
            y = 3.4;
        }
        _ => {}
    }

    if mount.class().is::<ChestBoatEntity>() {
        x = 0.15;
    } else if mount.class().is::<BoatEntity>() && passengers > 1 {
        // Otherwise they sit on top of each other
        x = if is_rider { 0.2 } else { -0.6 };
        if is_animal {
            x += 0.2;
        }
    }

    // The positions of these are not at the feet on Bedrock
    if mount.java_type() == T::Player {
        y -= PLAYER_OFFSET;
    }
    if passenger.java_type() == T::Player {
        y += PLAYER_OFFSET;
    }
    let is_centered = |cx: Cx| cx.class().is::<MinecartEntity>() || cx.class().is::<BoatEntity>();
    if is_centered(mount) {
        y -= mount.definition().height * 0.5;
    }
    if is_centered(passenger) || passenger.java_type() == T::Shulker {
        y += passenger.definition().height * 0.5;
    }
    if passenger.java_type() == T::FallingBlock {
        y += 0.995;
    }
    if let Some(armor_stand) = mount.class().find::<ArmorStandEntity>() {
        y -= armor_stand.y_offset(mount);
    }
    Vec3f::new(x, y, z)
}

fn set_seat(passenger: Cx, mount: &dyn Entity, index: usize, passengers: usize) {
    let mount = Cx::new(passenger.session, mount);
    let seat = seat_offset(passenger, mount, index, passengers);
    passenger.put_vector(entity_data_id::SEAT_OFFSET, seat);
    let player = passenger.session.player_entity();
    if passenger.entity.geyser_id() == player.geyser_id() {
        player.set_riding_in_front(seat.x > 0.0);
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
    let cx = Cx::new(session, passenger);
    lock_rotation(passenger, mount.class().is::<BoatEntity>());
    cx.set_flag(EntityFlag::Riding, true);
    set_seat(cx, mount, index, passengers);
    cx.update_bedrock_metadata();
}

pub fn stand_up(session: &GeyserSession, passenger: &dyn Entity) {
    let cx = Cx::new(session, passenger);
    lock_rotation(passenger, false);
    cx.set_flag(EntityFlag::Riding, false);
    cx.update_bedrock_metadata();
}

/// The vehicle has a different size now
pub fn update_seats(session: &GeyserSession, mount: &dyn Entity) {
    let passengers = mount.base().passengers();
    for (index, id) in passengers.iter().enumerate() {
        session.with_entity(*id, |passenger| {
            let cx = Cx::new(session, passenger);
            set_seat(cx, mount, index, passengers.len());
            cx.update_bedrock_metadata();
        });
    }
}

/// The passenger has a different size now
pub fn update_own_seat(session: &GeyserSession, passenger: &dyn Entity) {
    let Some(vehicle) = passenger.base().vehicle() else { return };
    session.with_entity(vehicle, |mount| {
        let passengers = mount.base().passengers();
        // It is the only one until the server has sent all of them
        let index = passengers.iter().position(|id| *id == passenger.geyser_id()).unwrap_or(0);
        let cx = Cx::new(session, passenger);
        set_seat(cx, mount, index, passengers.len().max(1));
        cx.update_bedrock_metadata();
    });
}
