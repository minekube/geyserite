//! Where an entity sits on its vehicle, which Bedrock doesn't know by itself
//!
//! Ported from: org/geysermc/geyser/util/EntityUtils.java

use bedrock_protocol_rs::types::{entity_data_id, EntityDataValue};

use super::class::living::{AnimalEntity, ArmorStandEntity, CamelEntity};
use super::class::vehicle::{BoatEntity, ChestBoatEntity, MinecartEntity};
use super::class::{Cx, TextDisplayEntity};
use super::player::PLAYER_OFFSET;
use super::{Entity, EntityFlag, JavaEntityType as T, Vec3f};
use crate::session::GeyserSession;

/// The seats of a happy ghast: in front, right, behind and left
const GHAST_SEATS: [(f32, f32); 4] = [(0.0, 1.7), (-1.7, 0.0), (0.0, -1.7), (1.7, 0.0)];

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
            if is_marker {
                0.0
            } else {
                0.1
            }
        }
        T::Endermite | T::Silverfish => 0.1,
        T::Piglin | T::PiglinBrute | T::ZombifiedPiglin => {
            if is_baby {
                -0.05
            } else {
                -0.45
            }
        }
        T::Drowned | T::Husk | T::ZombieVillager | T::Zombie => {
            if is_baby {
                0.0
            } else {
                -0.45
            }
        }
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
    let (mut x, mut z) = (0.0, 0.0);
    // Without it, players sit in the floor
    let mut y = seat_height(mount) + passenger_height(passenger, mount);
    if let Some(text) = passenger.class().find::<TextDisplayEntity>() {
        // The text itself is attached to the mount, and has the rest of its position
        y = 0.2;
        text.mark_dirty();
    }

    match mount.java_type() {
        T::Camel => {
            z = if passengers > 1 && !is_rider { -0.7 } else { 0.5 };
            if passengers > 1 && is_animal {
                z += 0.2;
            }
            if mount.flag(EntityFlag::Sitting) {
                let is_baby = mount.flag(EntityFlag::Baby);
                y += CamelEntity::SITTING_HEIGHT_DIFFERENCE * if is_baby { 0.5 } else { 1.0 };
            }
        }
        T::Chicken => z = -0.1,
        T::TraderLlama | T::Llama => z = -0.3,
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
    passenger.set_flag(EntityFlag::Riding, true);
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
    base.set_entity_data(entity_data_id::SEAT_LOCK_RIDER_ROTATION_DEGREES, EntityDataValue::Float(degrees));
    base.set_entity_data(entity_data_id::SEAT_HAS_ROTATION, EntityDataValue::Byte(lock));
    base.set_entity_data(entity_data_id::SEAT_ROTATION_OFFSET_DEGREES, EntityDataValue::Float(offset));
}

pub fn sit_down(session: &GeyserSession, passenger: &dyn Entity, mount: &dyn Entity, index: usize, passengers: usize) {
    let cx = Cx::new(session, passenger);
    lock_rotation(passenger, mount.class().is::<BoatEntity>());
    set_seat(cx, mount, index, passengers);
    cx.update_bedrock_metadata();
}

pub fn stand_up(session: &GeyserSession, passenger: &dyn Entity) {
    lock_rotation(passenger, false);
    fall_off(session, passenger);
}

/// The vehicle is gone
pub fn fall_off(session: &GeyserSession, passenger: &dyn Entity) {
    let cx = Cx::new(session, passenger);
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

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use geyserite_protocol_java::packets::clientbound::EntityMetadataValue;

    use super::*;
    use crate::entity::Pose;
    use crate::translator::protocol::bedrock::player_auth_input::tests::{spawn, standing_player};

    struct Vehicles {
        session: Arc<GeyserSession>,
        next_id: std::cell::Cell<i32>,
    }

    impl Vehicles {
        async fn new() -> Self {
            Self { session: standing_player().await, next_id: std::cell::Cell::new(100) }
        }

        fn spawn(&self, entity_type: T) -> Arc<dyn Entity> {
            let id = self.next_id.replace(self.next_id.get() + 1);
            spawn(&self.session, id, entity_type, (8.5, 64.0, 8.5))
        }

        /// As the server makes one
        fn baby(&self, entity_type: T) -> Arc<dyn Entity> {
            let entity = self.spawn(entity_type);
            let id = if entity_type == T::Piglin { 17 } else { 16 };
            let cx = Cx::new(&self.session, &*entity);
            cx.definition().translate_metadata(cx, id, &EntityMetadataValue::Boolean(true));
            assert!(cx.flag(EntityFlag::Baby));
            entity
        }

        #[track_caller]
        fn check(
            &self,
            passenger: &dyn Entity,
            mount: &dyn Entity,
            (index, passengers): (usize, usize),
            (x, y, z): (f32, f32, f32),
        ) {
            sit_down(&self.session, passenger, mount, index, passengers);
            let seat = passenger.base().build_entity_data().entries[&entity_data_id::SEAT_OFFSET].clone();
            let EntityDataValue::Vector3f(seat_x, seat_y, seat_z) = seat else {
                panic!("{seat:?}");
            };
            let is_near = |a: f32, b: f32| (a - b).abs() < 1e-4;
            assert!(
                is_near(seat_x, x) && is_near(seat_y, y) && is_near(seat_z, z),
                "{:?} on {:?}: {:?} instead of {:?}",
                passenger.java_entity_type(),
                mount.java_entity_type(),
                (seat_x, seat_y, seat_z),
                (x, y, z),
            );
        }
    }

    const ALONE: (usize, usize) = (0, 1);

    /// `EntityUtils.getMountedHeightOffset` and the offsets of the mounts in `updateMountOffset`.
    /// A creeper has no offset of its own.
    #[tokio::test]
    async fn every_vehicle_has_its_seat() {
        let vehicles = Vehicles::new().await;
        let creeper = vehicles.spawn(T::Creeper);
        for (mount, seat) in [
            (T::Pig, (0.0, 0.675, 0.0)),
            (T::OakBoat, (0.0, -0.4, 0.0)),
            (T::OakChestBoat, (0.15, -0.4, 0.0)),
            (T::BambooRaft, (0.0, -0.05, 0.0)),
            (T::BambooChestRaft, (0.15, -0.05, 0.0)),
            (T::Minecart, (0.0, -0.35, 0.0)),
            (T::ChestMinecart, (0.0, -0.35, 0.0)),
            (T::Camel, (0.0, 1.775, 0.5)),
            (T::CaveSpider, (0.0, 0.25, 0.0)),
            (T::Spider, (0.0, 0.45, 0.0)),
            (T::Chicken, (0.0, 0.35, -0.1)),
            (T::Donkey, (0.0, 0.95, 0.0)),
            (T::Mule, (0.0, 0.95, 0.0)),
            (T::Horse, (0.0, 1.2, 0.0)),
            (T::SkeletonHorse, (0.0, 1.0125, 0.0)),
            (T::Llama, (0.0, 1.122, -0.3)),
            (T::TraderLlama, (0.0, 1.122, -0.3)),
            (T::Hoglin, (0.0, 1.25, 0.0)),
            (T::Zoglin, (0.0, 1.25, 0.0)),
            (T::Piglin, (0.0, 1.794, 0.0)),
            (T::Phantom, (0.0, 0.175, 0.0)),
            (T::Mannequin, (0.0, 1.8, 0.0)),
            (T::Ravager, (0.0, 2.1, 0.0)),
            (T::Sniffer, (0.0, 1.8, 0.0)),
            (T::Strider, (0.0, 1.51, 0.0)),
            (T::HappyGhast, (0.0, 3.4, 1.7)),
            (T::ArmorStand, (0.0, 1.48125, 0.0)),
        ] {
            let mount = vehicles.spawn(mount);
            vehicles.check(&*creeper, &*mount, ALONE, seat);
        }
        let player = vehicles.session.player_entity();
        vehicles.check(&*creeper, player, ALONE, (0.0, 1.8 - PLAYER_OFFSET, 0.0));
        for (mount, height) in [(T::Hoglin, 0.5), (T::Zoglin, 0.57)] {
            vehicles.check(&*creeper, &*vehicles.baby(mount), ALONE, (0.0, height, 0.0));
        }
    }

    /// `EntityUtils.getHeightOffset` and the offsets of the passengers in `updateMountOffset`
    #[tokio::test]
    async fn every_passenger_has_its_height() {
        const PIG: f32 = 0.675;
        let vehicles = Vehicles::new().await;
        let pig = vehicles.spawn(T::Pig);
        let check = |passenger: &dyn Entity, height: f32| {
            vehicles.check(passenger, &*pig, ALONE, (0.0, PIG + height, 0.0));
        };
        for (types, height) in [
            (&[T::Allay, T::Vex][..], 0.4),
            (&[T::Skeleton, T::Stray, T::WitherSkeleton], -0.6),
            (&[T::ArmorStand, T::Endermite, T::Silverfish], 0.1),
            (&[T::Piglin, T::PiglinBrute, T::ZombifiedPiglin], -0.45),
            (&[T::Drowned, T::Husk, T::ZombieVillager, T::Zombie], -0.45),
            (&[T::Evoker, T::Illusioner, T::Pillager], -0.45),
            (&[T::Ravager, T::Vindicator, T::Witch], -0.45),
            (&[T::Cow, T::Wolf, T::Chicken], 0.14),
            (&[T::Shulker], 0.5),
            (&[T::Minecart], 0.35),
            (&[T::OakBoat], 0.3),
            (&[T::FallingBlock], 0.995),
        ] {
            for passenger in types {
                check(&*vehicles.spawn(*passenger), height);
            }
        }
        for (passenger, height) in [(T::Piglin, -0.05), (T::Zombie, 0.0)] {
            check(&*vehicles.baby(passenger), height);
        }
        check(vehicles.session.player_entity(), PLAYER_OFFSET - 0.35);
    }

    /// They are as high as the vehicle is on Java, whatever its seat
    #[tokio::test]
    async fn shulkers_fit_into_boats_and_minecarts() {
        let vehicles = Vehicles::new().await;
        let shulker = vehicles.spawn(T::Shulker);
        for (mount, height) in
            [(T::OakBoat, 0.3875), (T::BambooRaft, 0.3875), (T::Minecart, 0.3375), (T::ChestMinecart, 0.15)]
        {
            vehicles.check(&*shulker, &*vehicles.spawn(mount), ALONE, (0.0, height, 0.0));
        }
    }

    #[tokio::test]
    async fn passengers_sit_next_to_each_other() {
        let vehicles = Vehicles::new().await;
        let (creeper, cow) = (vehicles.spawn(T::Creeper), vehicles.spawn(T::Cow));

        let boat = vehicles.spawn(T::OakBoat);
        vehicles.check(&*creeper, &*boat, (0, 2), (0.2, -0.4, 0.0));
        vehicles.check(&*creeper, &*boat, (1, 2), (-0.6, -0.4, 0.0));
        vehicles.check(&*cow, &*boat, (0, 2), (0.4, -0.26, 0.0));
        vehicles.check(&*cow, &*boat, (1, 2), (-0.4, -0.26, 0.0));

        let camel = vehicles.spawn(T::Camel);
        vehicles.check(&*creeper, &*camel, (0, 2), (0.0, 1.775, 0.5));
        vehicles.check(&*creeper, &*camel, (1, 2), (0.0, 1.775, -0.7));
        vehicles.check(&*cow, &*camel, ALONE, (0.0, 1.915, 0.5));
        vehicles.check(&*cow, &*camel, (1, 2), (0.0, 1.915, -0.5));

        // Bedrock lowers the seats of a sitting camel by itself
        let cx = Cx::new(&vehicles.session, &*camel);
        cx.class().set_pose(cx, Pose::Sitting);
        vehicles.check(&*creeper, &*camel, ALONE, (0.0, 1.775, 0.5));

        let ghast = vehicles.spawn(T::HappyGhast);
        for (index, (x, z)) in [(0.0, 1.7), (-1.7, 0.0), (0.0, -1.7), (1.7, 0.0)].into_iter().enumerate() {
            vehicles.check(&*cow, &*ghast, (index, 4), (x, 3.4, z));
        }
    }

    #[tokio::test]
    async fn only_boats_lock_the_rotation() {
        let vehicles = Vehicles::new().await;
        let creeper = vehicles.spawn(T::Creeper);
        let (boat, pig) = (vehicles.spawn(T::OakBoat), vehicles.spawn(T::Pig));
        let locked = (1, 90.0, 1, -90.0);
        let free = (0, 0.0, 0, 0.0);
        let check = |(lock, degrees, has_rotation, offset), is_riding| {
            let data = creeper.base().build_entity_data().entries;
            for (id, value) in [
                (entity_data_id::SEAT_LOCK_RIDER_ROTATION, EntityDataValue::Byte(lock)),
                (entity_data_id::SEAT_LOCK_RIDER_ROTATION_DEGREES, EntityDataValue::Float(degrees)),
                (entity_data_id::SEAT_HAS_ROTATION, EntityDataValue::Byte(has_rotation)),
                (entity_data_id::SEAT_ROTATION_OFFSET_DEGREES, EntityDataValue::Float(offset)),
            ] {
                assert_eq!(data[&id], value, "{id}");
            }
            assert_eq!(creeper.base().get_flag(EntityFlag::Riding), is_riding);
        };
        sit_down(&vehicles.session, &*creeper, &*boat, 0, 1);
        check(locked, true);
        sit_down(&vehicles.session, &*creeper, &*pig, 0, 1);
        check(free, true);
        sit_down(&vehicles.session, &*creeper, &*boat, 0, 1);
        stand_up(&vehicles.session, &*creeper);
        check(free, false);
    }
}
