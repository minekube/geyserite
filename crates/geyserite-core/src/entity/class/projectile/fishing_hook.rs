//! The hook of a fishing rod
//!
//! Ported from: org/geysermc/geyser/entity/type/FishingHookEntity.java

use bedrock_protocol_rs::packet::SetEntityMotionPacket;
use bedrock_protocol_rs::types::entity_data_id;

use super::super::{Cx, EntityClass, Field, Rotation};
use super::ProjectileEntity;
use crate::entity::{EntityFlag, Vec3f};
use crate::level::block::{get_fluid, get_water_height, Fluid};
use crate::level::physics::CollisionManager;
use crate::origin::Shift;
use crate::util::BlockUtils;

const SIZE: f64 = 0.25;
/// Java sends the sound of the splash depending on the speed. A hook that is this high never
/// makes one on Bedrock, which players would take for a fish.
const SILENT_HEIGHT: f32 = 128.0;
/// The client removes a hook that touches lava. This far above the lava it stays, less may work too.
const HEIGHT_ABOVE_LAVA: f32 = 0.3;

/// What is known about the lava around a hook
#[derive(Clone, Copy, Default)]
struct Lava {
    /// The block of the hook when it was searched the last time
    searched_at: Option<(i32, i32, i32)>,
    /// The height of the highest lava block
    top: Option<i32>,
    /// What Java wants. A hook that floats has none on Bedrock.
    has_gravity: bool,
}

#[derive(Default)]
pub struct FishingHookEntity {
    parent: ProjectileEntity,
    cast_by_player: Field<bool>,
    // In the ids of Bedrock
    owner: Field<Option<u64>>,
    target: Field<Option<u64>>,
    is_hooked: Field<bool>,
    is_in_water: Field<bool>,
    /// Whether the client removed the hook by itself, as it used the rod
    retrieved_by_client: Field<bool>,
    lava: Field<Lava>,
}

impl EntityClass for FishingHookEntity {
    inherit!();

    fn initialize_metadata(&self, cx: Cx) {
        self.parent.initialize_metadata(cx);
        cx.base().set_head_yaw(0.0);
        cx.set_height(SILENT_HEIGHT);
        self.search_lava(cx, cx.base().position());
    }

    fn shift(&self, cx: Cx, by: Shift) {
        self.parent.shift(cx, by);
        self.lava.with(|lava| lava.searched_at = lava.searched_at.map(|block| by.block(block)));
    }

    fn set_gravity(&self, cx: Cx, no_gravity: bool) {
        if self.is_above_lava() {
            self.lava.with(|lava| lava.has_gravity = !no_gravity);
        } else {
            self.parent.set_gravity(cx, no_gravity);
        }
    }

    fn motion(&self, cx: Cx) -> Vec3f {
        // Without gravity the client would let it fly away
        if self.is_above_lava() {
            Vec3f::zero()
        } else {
            self.parent.motion(cx)
        }
    }

    fn despawn(&self, cx: Cx) {
        if self.cast_by_player.get() {
            cx.session.remove_local_fishing_hook(cx.entity.entity_id());
        }
        self.parent.despawn(cx);
    }

    fn move_relative_raw(&self, cx: Cx, delta: Vec3f, rotation: Rotation, on_ground: bool) {
        self.parent.move_relative_raw(cx, delta, rotation, on_ground);
        self.respawn_if_retrieved_by_client(cx);
    }

    fn move_absolute_raw(&self, cx: Cx, position: Vec3f, rotation: Rotation, on_ground: bool, teleported: bool) {
        self.parent.move_absolute_raw(cx, position, rotation, on_ground, teleported);
        self.respawn_if_retrieved_by_client(cx);
    }

    fn move_absolute_immediate(&self, cx: Cx, position: Vec3f, rotation: Rotation, on_ground: bool, teleported: bool) {
        let middle = position.up(SIZE as f32 / 2.0);
        let bounding_box = cx.bounding_box_at(middle, SIZE, SIZE);
        let mut touches_water = false;
        let mut collided = false;
        let mut blocks = CollisionManager::collidable_blocks_iterator(cx.session, &bounding_box);
        while blocks.has_next() {
            let (x, y, z) = (blocks.x(), blocks.y(), blocks.z());
            let block = cx.session.get_block_at(x, y, z);
            collided |= BlockUtils::get_collision(block)
                .is_some_and(|collision| collision.check_intersection_i(x, y, z, &bounding_box));
            let water_height = get_water_height(block);
            touches_water |= water_height != -1.0 && f64::from(position.y) <= f64::from(y) + water_height;
            blocks.next();
        }

        if !self.is_in_water.replace(touches_water) && touches_water {
            play_splash_sound(cx);
        }
        self.search_lava(cx, position);
        if collided {
            self.parent.move_absolute_immediate(cx, cx.base().position(), rotation, true, true);
        } else {
            self.parent.move_absolute_immediate(cx, position, rotation, on_ground, teleported);
        }
    }

    fn tick(&self, cx: Cx) {
        if cx.removed_in_void() || cx.base().vehicle().is_some() {
            return;
        }
        let base = cx.base();
        let is_in_block = !is_in_air(cx) && !cx.class().is_in_water(cx);
        if self.is_hooked.get() || is_in_block || base.is_on_ground() {
            base.set_motion(Vec3f::zero());
            return;
        }
        let motion = base.motion().down(cx.class().gravity(cx));
        cx.move_immediate(base.position().add(motion), base.is_on_ground());
        base.set_motion(motion.mul(cx.class().drag(cx)));
    }

    fn gravity(&self, cx: Cx) -> f32 {
        if !cx.class().is_in_water(cx) && !cx.base().is_on_ground() {
            0.03
        } else {
            0.0
        }
    }

    fn drag(&self, _cx: Cx) -> f32 {
        0.92
    }
}

impl FishingHookEntity {
    fn is_above_lava(&self) -> bool {
        self.lava.get().top.is_some()
    }

    /// Where the hook is on Bedrock, which is not in the lava
    pub fn above_lava(&self, position: Vec3f) -> Vec3f {
        let lowest = self.lava.get().top.map_or(f32::MIN, |top| top as f32 + 1.0 + HEIGHT_ABOVE_LAVA);
        Vec3f::new(position.x, position.y.max(lowest), position.z)
    }

    /// Looks for lava whenever the hook gets into another block. The blocks next to it count too, as
    /// the client moves the hook by itself.
    fn search_lava(&self, cx: Cx, position: Vec3f) {
        let block @ (x, y, z) = position.block();
        let before = self.lava.get();
        if before.searched_at == Some(block) {
            return;
        }
        let is_lava = |x, y, z| get_fluid(cx.session.get_block_at(x, y, z)) == Fluid::Lava;
        let top = (y - 1..=y + 1).rev().find(|y| (x - 1..=x + 1).any(|x| (z - 1..=z + 1).any(|z| is_lava(x, *y, z))));
        let has_gravity = if before.top.is_some() { before.has_gravity } else { cx.flag(EntityFlag::HasGravity) };
        self.lava.set(Lava { searched_at: Some(block), top, has_gravity });
        if top.is_some() == before.top.is_some() {
            return;
        }
        cx.set_flag(EntityFlag::HasGravity, top.is_none() && has_gravity);
        if cx.base().is_valid() {
            cx.update_bedrock_metadata();
            let motion = cx.class().motion(cx);
            cx.session.send_packet(&SetEntityMotionPacket::new(cx.entity.geyser_id(), motion.into()));
        }
    }

    pub fn set_owner(&self, cx: Cx, owner_geyser_id: u64) {
        self.owner.set(Some(owner_geyser_id));
        cx.put_long(entity_data_id::OWNER_EID, owner_geyser_id as i64);
        if owner_geyser_id == cx.session.player_entity().geyser_id() {
            self.cast_by_player.set(true);
            cx.session.add_local_fishing_hook(cx.entity.entity_id());
        }
    }

    pub fn owner_geyser_id(&self) -> Option<u64> {
        self.owner.get()
    }

    pub fn target_geyser_id(&self) -> Option<u64> {
        self.target.get()
    }

    pub fn set_hooked_entity(&self, cx: Cx, entity_id: i32) {
        // 0 is none
        let hooked = cx.session.get_entity_by_java_id(entity_id - 1).map(|entity| entity.geyser_id());
        self.is_hooked.set(hooked.is_some());
        if let Some(hooked) = hooked {
            self.target.set(Some(hooked));
            cx.put_long(entity_data_id::TARGET_EID, hooked as i64);
        }
    }

    /// The client removes the hook as soon as the player uses the rod. If the server doesn't want
    /// that, for example because of a plugin, it still moves the hook. Only then it is spawned
    /// again, and not by our own simulation, as the real removal could still be on its way.
    pub fn mark_retrieved_by_client(&self) {
        if self.cast_by_player.get() {
            self.retrieved_by_client.set(true);
        }
    }

    /// The client never shows an entity again that it removed, so the hook gets a new id.
    fn respawn_if_retrieved_by_client(&self, cx: Cx) {
        if self.retrieved_by_client.replace(false) {
            if let Some(entity) = cx.entity_by_geyser_id(cx.entity.geyser_id()) {
                cx.session.entity_cache().write().reassign_geyser_id(&entity);
                if !self.is_hooked.get() {
                    // The new one never pulled anybody
                    cx.base().forget_entity_data(entity_data_id::TARGET_EID);
                }
                cx.class().spawn(cx);
                cx.session.camera_view().on_entity_respawned(cx.entity);
            }
        }
    }
}

fn is_in_air(cx: Cx) -> bool {
    /// `Block.JAVA_AIR_ID`
    const AIR: i32 = 0;
    cx.block_at(cx.base().position()) == AIR
}

fn play_splash_sound(cx: Cx) {
    if cx.base().is_silent() {
        return;
    }
    let motion = cx.base().motion();
    let speed = (0.2 * (motion.x * motion.x + motion.z * motion.z) + motion.y * motion.y).sqrt();
    cx.play_sound("random.splash", (0.2 * speed).min(1.0), 1.0 + rand::random::<f32>() * 0.3);
}

#[cfg(test)]
mod tests {
    use bedrock_protocol_rs::packet::{MoveEntityDeltaFlag, MoveEntityDeltaPacket};
    use geyserite_protocol_java::data::EntityType;

    use super::*;
    use crate::translator::protocol::bedrock::player_auth_input::tests::{place, spawn, standing_player};

    /// The client would remove a hook in lava, so it floats above.
    #[tokio::test]
    async fn a_hook_floats_over_lava() {
        let session = standing_player().await;
        place(&session, (8, 64, 8), "minecraft:lava");
        let hook = spawn(&session, 5, EntityType::FishingBobber, (8.5, 67.0, 8.5));
        let cx = Cx::new(&session, hook.as_ref());
        cx.class().set_motion(cx, Vec3f::new(0.0, -0.1, 0.0));
        let height = |java: f32| java + hook.bedrock_offset();
        let on_the_lava = 65.0 + HEIGHT_ABOVE_LAVA;
        let move_by = |y: f32| {
            cx.class().move_relative(cx, Vec3f::new(0.0, y, 0.0), cx.rotation(), false);
            session.take_sent::<MoveEntityDeltaPacket>().pop()
        };
        let falls = || (cx.flag(EntityFlag::HasGravity), cx.class().motion(cx).y);
        assert_eq!((hook.bedrock_position().y, falls()), (height(67.0), (true, -0.1)));

        session.take_sent::<SetEntityMotionPacket>();
        let packet = move_by(-2.5).unwrap();
        assert_eq!((packet.y, falls()), (on_the_lava, (false, 0.0)));
        assert_eq!(session.take_sent::<SetEntityMotionPacket>().pop().unwrap().motion.y, 0.0);

        // It moves on Java, but not on Bedrock
        let packet = move_by(-0.2);
        assert!(packet.is_none_or(|packet| !packet.has_flag(MoveEntityDeltaFlag::HasY)));
        assert_eq!(hook.bedrock_position().y, on_the_lava);

        // Java says that it has none, and that it has some again
        for (no_gravity, has_gravity) in [(true, false), (false, true)] {
            cx.class().set_gravity(cx, no_gravity);
            assert!(!cx.flag(EntityFlag::HasGravity));
            assert_eq!(move_by(3.0).unwrap().y, height(67.3));
            assert_eq!(falls(), (has_gravity, -0.1));
            move_by(-3.0);
        }
    }
}
