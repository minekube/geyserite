//! The hook of a fishing rod
//!
//! Ported from: org/geysermc/geyser/entity/type/FishingHookEntity.java

use bedrock_protocol_rs::types::entity_data_id;

use super::super::{Cx, EntityClass, Field, Rotation};
use super::ProjectileEntity;
use crate::entity::Vec3f;
use crate::level::block::get_water_height;
use crate::level::physics::CollisionManager;
use crate::util::BlockUtils;

const SIZE: f64 = 0.25;
/// Java sends the sound of the splash depending on the speed. A hook that is this high never
/// makes one on Bedrock, which players would take for a fish.
const SILENT_HEIGHT: f32 = 128.0;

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
}

impl EntityClass for FishingHookEntity {
    inherit!();

    fn initialize_metadata(&self, cx: Cx) {
        self.parent.initialize_metadata(cx);
        cx.base().set_head_yaw(0.0);
        cx.set_height(SILENT_HEIGHT);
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
        let mut blocks =
            CollisionManager::collidable_blocks_iterator(cx.session, &bounding_box);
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
        if !cx.class().is_in_water(cx) && !cx.base().is_on_ground() { 0.03 } else { 0.0 }
    }

    fn drag(&self, _cx: Cx) -> f32 {
        0.92
    }
}

impl FishingHookEntity {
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
