//! What all entities have in common
//!
//! Ported from: org/geysermc/geyser/entity/type/Entity.java

use std::sync::LazyLock;

use bedrock_protocol_rs::packet::{
    AddEntityPacket, EntityProperties, MoveEntityAbsolutePacket, MoveEntityDeltaFlag, MoveEntityDeltaPacket,
    RemoveEntityPacket, SetEntityDataPacket,
};
use bedrock_protocol_rs::types::{entity_data_id, EntityDataMap, EntityDataValue};
use geyserite_protocol_java::packets::serverbound::Hand;

use super::living::MobEntity;
use super::{Cx, EntityClass, Rotation};
use crate::entity::{base, Entity, EntityFlag, JavaEntityType, OwnedNametagContext, Pose, Vec3f};
use crate::translator::protocol::java::set_passengers::remove_passengers;
use crate::translator::text::convert_message_raw;
use crate::translator::text_budget::TextBudget;
use crate::util::{InteractionResult, InteractiveTag};

/// The class `Entity` itself, which all others inherit from
#[derive(Default)]
pub struct Root;

impl EntityClass for Root {
    /// Like `Entity` in Java, it has no superclass
    fn parent(&self) -> Option<&dyn EntityClass> {
        None
    }
}

pub fn initialize_metadata(cx: Cx) {
    let max_air = cx.class().max_air(cx);
    cx.base().set_air_supply_max(max_air);
    cx.class().set_air_supply(cx, max_air.into());

    cx.put(entity_data_id::SCALE, EntityDataValue::Float(cx.base().scale()));
    cx.put(entity_data_id::COLOR, EntityDataValue::Byte(0));
    cx.class().set_dimensions_from_pose(cx, Pose::Standing);
    cx.put(entity_data_id::WIDTH, EntityDataValue::Float(cx.base().bounding_box_width()));
    cx.put(entity_data_id::HEIGHT, EntityDataValue::Float(cx.base().bounding_box_height()));
    for flag in [
        EntityFlag::HasGravity,
        EntityFlag::HasCollision,
        EntityFlag::CanShowName,
        EntityFlag::CanClimb,
        EntityFlag::HiddenWhenInvisible,
        // The server sends the sounds, the client must not play its own
        EntityFlag::Silent,
    ] {
        cx.set_flag(flag, true);
    }
}

/// The system property `Geyser.PrintEntitySpawnDebug` in Java
static PRINT_ENTITY_SPAWN_DEBUG: LazyLock<bool> =
    LazyLock::new(|| crate::config::is_on("GEYSER_PRINT_ENTITY_SPAWN_DEBUG", false));

pub fn spawn(cx: Cx) {
    let base = cx.base();
    let position = base::spawn_position(cx.session, cx.entity.bedrock_position());
    let motion = cx.class().motion(cx);
    let (int_properties, float_properties) = base.drain_registered_entity_properties();
    let geyser_id = base.geyser_id();
    let mut packet = AddEntityPacket {
        unique_entity_id: geyser_id as i64,
        runtime_entity_id: geyser_id,
        identifier: cx.entity.bedrock_definition().identifier().to_string(),
        position: (position.x, position.y, position.z),
        motion: (motion.x, motion.y, motion.z),
        rotation: (base.pitch(), base.yaw()),
        head_rotation: base.head_yaw(),
        body_rotation: base.yaw(),
        metadata: base.take_entity_data(),
        properties: EntityProperties { int_properties, float_properties },
        ..Default::default()
    };
    cx.class().add_spawn_data(cx, &mut packet);
    base.set_valid(true);
    cx.session.send_packet(&packet);
    // The level is off without the debug mode
    if *PRINT_ENTITY_SPAWN_DEBUG {
        let (java_type, java_id) = (cx.entity.java_entity_type(), base.entity_id());
        tracing::debug!(
            "Spawned entity {java_type:?} at location {:?} with id {geyser_id} (java id {java_id})",
            base.position()
        );
    }
}

pub fn despawn(cx: Cx) {
    let base = cx.base();
    if !base.is_valid() {
        return;
    }
    remove_passengers(cx.session, cx.entity);
    cx.session.send_packet(&RemoveEntityPacket::new(base.geyser_id() as i64));
    if let Some(origin) = cx.session.origin() {
        origin.entity_removed(base.geyser_id());
    }
    base.set_valid(false);
}

/// Takes the entity from the client and adds it where it is now, with everything the client knew about it.
///
/// The client doesn't move an entity that far. It lets it glide in some steps, even in a teleport. After the first one
/// the entity is somewhere without a chunk, where nothing happens anymore, and stays there.
pub fn show_again(cx: Cx) {
    let base = cx.base();
    if !base.is_valid() {
        return;
    }
    cx.session.send_packet(&RemoveEntityPacket::new(base.geyser_id() as i64));
    base.repeat_entity_properties();
    cx.class().spawn_again(cx);
}

/// The entity is not on this vehicle anymore.
///
/// The server doesn't send positions of passengers. If the player steers the entity it would
/// continue from where it was before, and the server would say it moved too quickly.
pub fn stop_riding(cx: Cx, previous_vehicle: &dyn Entity) {
    let base = cx.base();
    cx.class().set_vehicle(cx, None);
    if cx.session.should_simulate_vehicle(base.geyser_id()) {
        let position = previous_vehicle.position();
        base.set_position(position);
        cx.session.sync_client_vehicle_position(cx.entity, position.to_f64());
    }
}

pub fn move_relative_raw(cx: Cx, delta: Vec3f, rotation: Rotation, on_ground: bool) {
    // The client moves the vehicle it controls by itself
    if cx.is_simulated() {
        return;
    }
    let base = cx.base();
    let landed_or_left = base.is_on_ground() != on_ground;
    cx.session.move_client_vehicle(cx.entity, delta.to_f64());
    let moved = base.move_by(delta, rotation.yaw, rotation.pitch, rotation.head_yaw);
    base.set_on_ground(on_ground);
    if !base.is_valid() {
        return;
    }

    let position = cx.entity.bedrock_position_from(moved.position, moved.offset);
    let previous = moved.previous_rotation;
    let mut packet = MoveEntityDeltaPacket {
        runtime_entity_id: base.geyser_id(),
        x: position.x,
        y: position.y,
        z: position.z,
        pitch: rotation.pitch,
        yaw: rotation.yaw,
        head_yaw: rotation.head_yaw,
        ..Default::default()
    };
    packet.set_flag(MoveEntityDeltaFlag::HasX, delta.x != 0.0);
    packet.set_flag(MoveEntityDeltaFlag::HasY, delta.y != 0.0);
    packet.set_flag(MoveEntityDeltaFlag::HasZ, delta.z != 0.0);
    packet.set_flag(MoveEntityDeltaFlag::HasPitch, rotation.pitch != previous.x);
    packet.set_flag(MoveEntityDeltaFlag::HasYaw, rotation.yaw != previous.y);
    packet.set_flag(MoveEntityDeltaFlag::HasHeadYaw, rotation.head_yaw != previous.z);
    // Nothing to tell the client. Geyser sends it anyway
    if packet.flags == 0 && !landed_or_left {
        return;
    }
    packet.set_flag(MoveEntityDeltaFlag::OnGround, on_ground);
    cx.session.send_packet(&packet);
}

pub fn move_absolute_raw(cx: Cx, position: Vec3f, rotation: Rotation, on_ground: bool, teleported: bool) {
    let base = cx.base();
    base.set_position(position);
    cx.class().set_yaw(cx, rotation.yaw);
    cx.class().set_pitch(cx, rotation.pitch);
    cx.class().set_head_yaw(cx, rotation.head_yaw);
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

pub fn send_spectate_invisible(cx: Cx, hidden: bool) {
    if !cx.base().is_valid() {
        return;
    }
    let mut metadata = EntityDataMap::new();
    metadata.flags = if hidden { cx.entity.spectate_hidden_flags() } else { cx.base().flags() };
    cx.session.send_packet(&SetEntityDataPacket::new(cx.entity.geyser_id()).with_metadata(metadata));
}

pub fn set_flags(cx: Cx, flags: i8) {
    // Otherwise entities that are immune to fire sometimes flicker
    cx.set_flag(EntityFlag::OnFire, flags & 0x01 != 0 && !cx.flag(EntityFlag::FireImmune));
    cx.class().set_sneaking(cx, flags & 0x02 != 0);
    cx.set_flag(EntityFlag::Sprinting, flags & 0x08 != 0);
    cx.set_flag(EntityFlag::Gliding, flags & i8::MIN != 0);
    cx.class().set_invisible(cx, flags & 0x20 != 0);
}

pub fn set_custom_name(cx: Cx, name: Option<String>) {
    let name = name.map(|name| TextBudget::NAME.run(|| convert_message_raw(&name, &cx.session.locale())));
    let context = OwnedNametagContext::for_session(cx.session);
    cx.entity.set_custom_name(name, &context.as_context(&cx.session.scoreboard()));
}

pub fn set_custom_name_visible(cx: Cx, visible: bool) {
    let context = OwnedNametagContext::for_session(cx.session);
    cx.entity.set_custom_name_visible(visible, &context.as_context(&cx.session.scoreboard()));
}

pub fn set_pose(cx: Cx, pose: Pose) {
    cx.set_flag(EntityFlag::Sleeping, pose == Pose::Sleeping);
    // Only the pose tells if an entity really swims, and not the flags from Java
    cx.set_flag(EntityFlag::Swimming, pose == Pose::Swimming);
    cx.class().set_dimensions_from_pose(cx, pose);
}

/// 140 is when freezing starts to hurt
const FROZEN_TICKS: i32 = 140;

pub fn set_freezing(cx: Cx, ticks: i32) -> f32 {
    let frozen = ticks.min(FROZEN_TICKS) as f32 / FROZEN_TICKS as f32;
    cx.put(entity_data_id::FREEZING_EFFECT_STRENGTH, EntityDataValue::Float(frozen));
    frozen
}

pub fn test_interaction(cx: Cx, hand: Hand) -> InteractiveTag {
    if cx.class().is_alive(cx) && cx.is_leashable() {
        if cx.is_leashed_to_player() {
            return InteractiveTag::Unleash;
        }
        if cx.is(&cx.item_in_hand(hand), "lead") && cx.class().can_be_leashed(cx) {
            return InteractiveTag::Leash;
        }
    }
    InteractiveTag::None
}

pub fn interact(cx: Cx, hand: Hand) -> InteractionResult {
    let item = cx.item_in_hand(hand);
    if cx.is(&item, "shears") {
        let mob = cx.class().find::<MobEntity>();
        if has_leashes_to_drop(cx) || !cx.session.sneaking() && mob.is_some_and(|mob| mob.can_shear_equipment(cx)) {
            return InteractionResult::Success;
        }
    } else if cx.class().is_alive(cx) && cx.is_leashable() {
        // Players can't take what another player holds
        let held_by_player = || {
            cx.entity_by_geyser_id(cx.base().leash_holder_bedrock_id() as u64)
                .is_some_and(|holder| holder.java_entity_type() == JavaEntityType::Player)
        };
        if cx.is_leashed_to_player() || cx.is(&item, "lead") && !held_by_player() {
            return InteractionResult::Success;
        }
    }
    InteractionResult::Pass
}

/// How far away the leashes are that shears cut
const LEASH_SEARCH_SIZE: f64 = 32.0;

/// Whether shears would cut a leash that holds this entity, or one that this entity holds.
pub fn has_leashes_to_drop(cx: Cx) -> bool {
    if cx.is_leashable() && cx.is_leashed() {
        return true;
    }
    let search = cx.bounding_box_at(cx.base().position(), LEASH_SEARCH_SIZE, LEASH_SEARCH_SIZE);
    let entities = cx.session.entity_cache().read().all_entities();
    entities.iter().any(|entity| {
        let leashed = entity.base();
        leashed.leash_holder_bedrock_id() == cx.base().geyser_id() as i64
            && search.intersects(&cx.bounding_box_at(
                leashed.position(),
                leashed.bounding_box_width().into(),
                leashed.bounding_box_height().into(),
            ))
    })
}

#[cfg(test)]
mod tests {
    use geyserite_protocol_java::data::EntityType;

    use super::*;
    use crate::translator::protocol::bedrock::player_auth_input::tests::{spawn, standing_player};

    #[tokio::test]
    async fn a_movement_by_nothing_is_only_sent_when_the_entity_lands_or_leaves_the_ground() {
        let session = standing_player().await;
        let stand = spawn(&session, 7, EntityType::ArmorStand, (4.5, 64.0, 4.5));
        let cx = Cx::new(&session, &*stand);
        let flags = |delta, on_ground| {
            session.sent_packets.lock().clear();
            move_relative_raw(cx, delta, cx.rotation(), on_ground);
            session.take_sent::<MoveEntityDeltaPacket>().iter().map(|packet| packet.flags).collect::<Vec<_>>()
        };
        let (still, on_ground) = (Vec3f::zero(), MoveEntityDeltaFlag::OnGround.bit());
        cx.base().set_on_ground(false);
        assert!(flags(still, false).is_empty());
        assert_eq!(flags(still, true), [on_ground]);
        assert!(flags(still, true).is_empty());
        assert_eq!(flags(Vec3f::new(0.0, 1.0, 0.0), true), [on_ground | MoveEntityDeltaFlag::HasY.bit()]);
        assert_eq!(flags(still, false), [0]);
    }
}
