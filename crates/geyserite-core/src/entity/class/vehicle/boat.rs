//! Boats and rafts, with and without a chest
//!
//! Ported from: org/geysermc/geyser/entity/type/BoatEntity.java
//! Ported from: org/geysermc/geyser/entity/type/ChestBoatEntity.java

use bedrock_protocol_rs::packet::MoveEntityAbsolutePacket;
use bedrock_protocol_rs::types::{entity_data_id, EntityDataValue};
use geyserite_protocol_java::data::EntityType;
use geyserite_protocol_java::packets::serverbound::Hand;

use super::super::{Cx, EntityClass, Field, Root, Rotation};
use crate::entity::{EntityFlag, Vec3f};
use crate::util::{InteractionResult, InteractiveTag};

/// Without this boats don't move in water. It is the one of the Bedrock server, but without
/// waves, as Java doesn't move the boat up and down.
const BUOYANCY_DATA: &str = concat!(
    r#"{"apply_gravity":true,"base_buoyancy":1.0,"big_wave_probability":0.02999999932944775,"#,
    r#""big_wave_speed":10.0,"drag_down_on_buoyancy_removed":0.0,"#,
    r#""liquid_blocks":["minecraft:water","minecraft:flowing_water"],"simulate_waves":false}"#,
);

/// How far the paddles move every other tick
const ROWING_SPEED: f32 = 0.04;

#[derive(Default)]
pub struct BoatEntity {
    parent: Root,
    paddling_left: Field<bool>,
    paddling_right: Field<bool>,
    paddle_time_left: Field<f32>,
    paddle_time_right: Field<f32>,
    row_this_tick: Field<bool>,
}

impl EntityClass for BoatEntity {
    inherit!();

    fn initialize_metadata(&self, cx: Cx) {
        self.parent.initialize_metadata(cx);
        // Otherwise nobody can stand on it
        cx.set_flag(EntityFlag::Collidable, true);
        let base = cx.base();
        // Boats look to the side on Bedrock
        base.set_rotation(base.yaw() + 90.0, 0.0, base.head_yaw() + 90.0);
        let variant = BoatVariant::of(cx.java_type()).unwrap_or(BoatVariant::Oak);
        cx.put_int(entity_data_id::VARIANT, variant as i32);
        cx.put_byte(entity_data_id::IS_BUOYANT, 1);
        cx.put(entity_data_id::BUOYANCY_DATA, EntityDataValue::String(BUOYANCY_DATA.to_string()));
    }

    fn move_absolute_raw(&self, cx: Cx, position: Vec3f, rotation: Rotation, on_ground: bool, teleported: bool) {
        let base = cx.base();
        base.set_position(position);
        base.set_rotation(rotation.yaw + 90.0, base.pitch(), rotation.yaw + 90.0);
        base.set_on_ground(on_ground);
        if base.is_valid() {
            cx.session.send_packet(&MoveEntityAbsolutePacket {
                runtime_entity_id: base.geyser_id(),
                position: cx.entity.bedrock_position().into(),
                rotation: cx.class().bedrock_rotation(cx).into(),
                on_ground,
                teleported,
                force_move: false,
                force_completion: false,
            });
        }
    }

    fn move_relative_raw(&self, cx: Cx, delta: Vec3f, rotation: Rotation, on_ground: bool) {
        let yaw = rotation.yaw;
        self.parent.move_relative_raw(cx, delta, Rotation { yaw, pitch: 0.0, head_yaw: yaw }, on_ground);
    }

    fn update_position_and_rotation(&self, cx: Cx, delta: Vec3f, yaw: f32, _pitch: f32, on_ground: bool) {
        let rotation = Rotation { yaw: yaw + 90.0, ..Default::default() };
        cx.class().move_relative(cx, delta, rotation, on_ground);
    }

    fn update_rotation(&self, cx: Cx, yaw: f32, _pitch: f32, on_ground: bool) {
        let rotation = Rotation { yaw: yaw + 90.0, ..Default::default() };
        cx.class().move_relative_raw(cx, Vec3f::zero(), rotation, on_ground);
    }

    fn set_leash_holder_id(&self, cx: Cx, holder: i64) {
        cx.base().set_leash_holder_bedrock_id(holder);
        cx.put_long(entity_data_id::LEASH_HOLDER, holder);
    }

    fn test_interaction(&self, cx: Cx, hand: Hand) -> InteractiveTag {
        match self.parent.test_interaction(cx, hand) {
            InteractiveTag::None if !cx.session.sneaking() && cx.base().passengers().len() < 2 => {
                InteractiveTag::RideBoat
            }
            tag => tag,
        }
    }

    fn interact(&self, cx: Cx, hand: Hand) -> InteractionResult {
        match self.parent.interact(cx, hand) {
            InteractionResult::Pass if !cx.session.sneaking() => InteractionResult::Success,
            result => result,
        }
    }

    fn tick(&self, cx: Cx) {
        let session = cx.session;
        if session.player_entity().vehicle() == Some(cx.entity.geyser_id()) {
            // Java sends this every tick
            session.send_paddle_boat(session.steering_left(), session.steering_right());
            // The client moves the paddles of the boat that it controls by itself
            if session.in_client_predicted_vehicle() {
                return;
            }
        }
        let row = !self.row_this_tick.get();
        self.row_this_tick.set(row);
        if !row || !cx.has_passengers() {
            return;
        }
        // Java sends if somebody rows, and Bedrock wants to know for how long
        let mut is_rowing = false;
        for (paddling, time, id) in [
            (&self.paddling_left, &self.paddle_time_left, entity_data_id::ROW_TIME_LEFT),
            (&self.paddling_right, &self.paddle_time_right, entity_data_id::ROW_TIME_RIGHT),
        ] {
            if paddling.get() {
                is_rowing = true;
                time.set(time.get() + ROWING_SPEED);
                cx.put_float(id, time.get());
            }
        }
        if is_rowing {
            cx.update_bedrock_metadata();
        }
    }
}

impl BoatEntity {
    pub fn set_paddling_left(&self, cx: Cx, paddling: bool) {
        self.paddling_left.set(paddling);
        if !paddling {
            self.paddle_time_left.set(0.0);
            cx.put_float(entity_data_id::ROW_TIME_LEFT, 0.0);
        }
    }

    pub fn set_paddling_right(&self, cx: Cx, paddling: bool) {
        self.paddling_right.set(paddling);
        if !paddling {
            self.paddle_time_right.set(0.0);
            cx.put_float(entity_data_id::ROW_TIME_RIGHT, 0.0);
        }
    }
}

/// The wood of the boat, in the order of Bedrock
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
    /// Java has an entity type for each of them, with and without a chest.
    pub fn of(kind: EntityType) -> Option<Self> {
        use EntityType as T;
        Some(match kind {
            T::OakBoat | T::OakChestBoat => Self::Oak,
            T::SpruceBoat | T::SpruceChestBoat => Self::Spruce,
            T::BirchBoat | T::BirchChestBoat => Self::Birch,
            T::JungleBoat | T::JungleChestBoat => Self::Jungle,
            T::AcaciaBoat | T::AcaciaChestBoat => Self::Acacia,
            T::DarkOakBoat | T::DarkOakChestBoat => Self::DarkOak,
            T::MangroveBoat | T::MangroveChestBoat => Self::Mangrove,
            T::BambooRaft | T::BambooChestRaft => Self::Bamboo,
            T::CherryBoat | T::CherryChestBoat => Self::Cherry,
            T::PaleOakBoat | T::PaleOakChestBoat => Self::PaleOak,
            T::PoplarBoat | T::PoplarChestBoat => Self::Poplar,
            _ => return None,
        })
    }
}

#[derive(Default)]
pub struct ChestBoatEntity {
    parent: BoatEntity,
}

impl EntityClass for ChestBoatEntity {
    inherit!();

    fn test_interaction(&self, cx: Cx, hand: Hand) -> InteractiveTag {
        if opens_chest(cx) {
            InteractiveTag::OpenContainer
        } else {
            self.parent.test_interaction(cx, hand)
        }
    }

    fn interact(&self, cx: Cx, hand: Hand) -> InteractionResult {
        if opens_chest(cx) {
            InteractionResult::Success
        } else {
            self.parent.interact(cx, hand)
        }
    }
}

fn opens_chest(cx: Cx) -> bool {
    cx.has_passengers() || cx.session.sneaking()
}
