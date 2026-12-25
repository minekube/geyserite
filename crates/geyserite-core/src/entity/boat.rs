//! Boats, which are turned by 90 degrees on Bedrock and need to be told how to swim
//!
//! Ported from: org/geysermc/geyser/entity/type/BoatEntity.java

use bedrock_protocol_rs::types::{entity_data_id, EntityDataValue};
use geyserite_protocol_java::data::EntityType as T;
use parking_lot::Mutex;

use super::{Entity, EntityFlag};
use crate::session::GeyserSession;

/// From the Bedrock server, but without the waves, as Java boats don't bob up and down
const BUOYANCY: &str = "{\"apply_gravity\":true,\"base_buoyancy\":1.0,\"big_wave_probability\":0.02999999932944775,\
\"big_wave_speed\":10.0,\"drag_down_on_buoyancy_removed\":0.0,\"liquid_blocks\":[\"minecraft:water\",\
\"minecraft:flowing_water\"],\"simulate_waves\":false}";

const ROWING_SPEED: f32 = 0.04;

/// The order is the one of Bedrock
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoatVariant {
    Oak,
    Spruce,
    Birch,
    Jungle,
    Acacia,
    DarkOak,
    Mangrove,
    Bamboo,
    Cherry,
    PaleOak,
    Poplar,
}

impl BoatVariant {
    /// Java has an entity type for each of them, with and without a chest
    pub fn from_entity_type_id(id: i32) -> Option<Self> {
        Some(match T::from_id(id.try_into().ok()?)? {
            T::AcaciaBoat | T::AcaciaChestBoat => Self::Acacia,
            T::BambooRaft | T::BambooChestRaft => Self::Bamboo,
            T::BirchBoat | T::BirchChestBoat => Self::Birch,
            T::CherryBoat | T::CherryChestBoat => Self::Cherry,
            T::DarkOakBoat | T::DarkOakChestBoat => Self::DarkOak,
            T::JungleBoat | T::JungleChestBoat => Self::Jungle,
            T::MangroveBoat | T::MangroveChestBoat => Self::Mangrove,
            T::OakBoat | T::OakChestBoat => Self::Oak,
            T::PaleOakBoat | T::PaleOakChestBoat => Self::PaleOak,
            T::PoplarBoat | T::PoplarChestBoat => Self::Poplar,
            T::SpruceBoat | T::SpruceChestBoat => Self::Spruce,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paddle {
    Left,
    Right,
}

impl Paddle {
    fn time_id(self) -> u32 {
        match self {
            Self::Left => entity_data_id::ROW_TIME_LEFT,
            Self::Right => entity_data_id::ROW_TIME_RIGHT,
        }
    }
}

pub struct Boat {
    variant: BoatVariant,
    rowing: Mutex<Rowing>,
}

#[derive(Default)]
struct Rowing {
    /// How long each paddle moves, left and right, if it does
    times: [Option<f32>; 2],
    skips_tick: bool,
}

impl Boat {
    pub fn new(entity: &dyn Entity, variant: BoatVariant) -> Self {
        let base = entity.base();
        base.set_rotation(base.yaw() + 90.0, 0.0, base.head_yaw() + 90.0);
        // Otherwise players fall through it
        base.set_flag(EntityFlag::Collidable, true);
        base.set_entity_data(entity_data_id::VARIANT, EntityDataValue::Int(variant as i32));
        // Otherwise it doesn't move on land and doesn't fall
        base.set_entity_data(entity_data_id::IS_BUOYANT, EntityDataValue::Byte(1));
        base.set_entity_data(
            entity_data_id::BUOYANCY_DATA,
            EntityDataValue::String(BUOYANCY.to_string()),
        );
        Self { variant, rowing: Mutex::default() }
    }

    pub fn variant(&self) -> BoatVariant {
        self.variant
    }

    pub fn set_paddling(&self, entity: &dyn Entity, paddle: Paddle, paddles: bool) {
        let mut rowing = self.rowing.lock();
        let time = &mut rowing.times[paddle as usize];
        if paddles {
            time.get_or_insert(0.0);
        } else {
            *time = None;
            entity.base().set_entity_data(paddle.time_id(), EntityDataValue::Float(0.0));
        }
    }

    pub fn tick(&self, session: &GeyserSession, entity: &dyn Entity) {
        if session.player_entity().vehicle() == Some(entity.geyser_id()) {
            // Java clients send it at this point of the tick, even if they don't steer
            session.send_paddle_boat(session.steering_left(), session.steering_right());
            // The client moves the paddles itself
            if session.in_client_predicted_vehicle() {
                return;
            }
        }

        // Bedrock wants to know how long they move, Java only sends that they do
        let mut rowing = self.rowing.lock();
        rowing.skips_tick = !rowing.skips_tick;
        if !rowing.skips_tick || entity.base().passengers().is_empty() {
            return;
        }
        let mut rows = false;
        for paddle in [Paddle::Left, Paddle::Right] {
            if let Some(time) = &mut rowing.times[paddle as usize] {
                *time += ROWING_SPEED;
                entity.base().set_entity_data(paddle.time_id(), EntityDataValue::Float(*time));
                rows = true;
            }
        }
        if rows {
            super::send_dirty_entity_data(session, entity);
        }
    }
}
