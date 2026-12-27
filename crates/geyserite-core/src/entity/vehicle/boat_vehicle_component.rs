//! Boat-specific steering and buoyancy state.
//!
//! Ported from: org/geysermc/geyser/entity/vehicle/BoatVehicleComponent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/vehicle/BoatVehicleComponent.java

use bedrock_protocol_rs::types::trig_math;

use crate::entity::Vec3f;
use crate::level::block::BlockState;
use crate::level::block::{get_slipperiness, get_water_height};
use crate::level::physics::BoundingBox;
use crate::util::block_utils::BlockUtils;
use crate::util::math::RADIANS_PER_DEGREE;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoatStatus {
    InWater,
    UnderWater,
    UnderFlowingWater,
    OnLand,
    InAir,
}

/// What the player does to the boat in a tick
#[derive(Debug, Clone, Copy)]
pub struct BoatControl {
    pub yaw: f32,
    pub motion: Vec3f,
    pub steers_left: bool,
    pub steers_right: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct BoatVehicleComponent {
    /// Unknown until the first tick
    pub status: Option<BoatStatus>,
    pub old_status: Option<BoatStatus>,
    pub water_level: f64,
    pub land_friction: f32,
    pub last_yd: f64,
    pub delta_rotation: f32,
}

impl Default for BoatVehicleComponent {
    fn default() -> Self {
        Self {
            status: None,
            old_status: None,
            water_level: f64::MIN,
            land_friction: 0.0,
            last_yd: 0.0,
            delta_rotation: 0.0,
        }
    }
}

impl BoatVehicleComponent {
    /// Ported from: `BoatVehicleComponent.controlBoat`
    pub fn control(&mut self, yaw: f32, input: (f32, f32)) -> BoatControl {
        let up = input.1 > 0.35;
        let down = input.1 < -0.35;
        let left = input.0 > 0.35;
        let right = input.0 < -0.35;
        if left {
            self.delta_rotation -= 1.0;
        }
        if right {
            self.delta_rotation += 1.0;
        }
        let mut acceleration = if right != left && !up && !down { 0.005 } else { 0.0 };
        if up {
            acceleration += 0.04;
        }
        if down {
            acceleration -= 0.005;
        }
        let yaw = yaw + self.delta_rotation;
        let radians = f64::from((yaw - 90.0) * RADIANS_PER_DEGREE);
        BoatControl {
            yaw,
            motion: Vec3f::new(trig_math::sin(-radians) * acceleration, 0.0, trig_math::cos(radians) * acceleration),
            steers_left: right && !left || up,
            steers_right: left && !right || up,
        }
    }

    /// Updates Java's boat water/land status from the complete bounding box,
    /// rather than sampling only the block under its centre.
    pub fn update_status<F>(&mut self, bounding_box: &BoundingBox, mut block_at: F)
    where
        F: FnMut(i32, i32, i32) -> i32,
    {
        self.old_status = self.status;
        self.status = Some(self.get_status(bounding_box, &mut block_at));
    }

    /// Slows the boat down and lets it float or fall
    ///
    /// Ported from: `BoatVehicleComponent.floatBoat`
    pub fn float_boat(
        &mut self,
        bounding_box: &BoundingBox,
        motion: Vec3f,
        mut gravity: f64,
        gravity_attribute: f64,
    ) -> Vec3f {
        let mut buoyancy = 0.0;
        let friction = match self.status {
            Some(BoatStatus::InWater) => {
                buoyancy = (self.water_level - bounding_box.min_y()) / bounding_box.size_y();
                0.9
            }
            Some(BoatStatus::UnderFlowingWater) => {
                gravity = 7.0e-4;
                0.9
            }
            Some(BoatStatus::UnderWater) => {
                buoyancy = 0.01;
                0.45
            }
            Some(BoatStatus::InAir) => 0.9,
            Some(BoatStatus::OnLand) => {
                let friction = self.land_friction;
                self.land_friction /= 2.0;
                friction
            }
            None => 0.05,
        };
        self.delta_rotation *= friction;
        let mut y = motion.y - gravity as f32;
        if buoyancy > 0.0 {
            y = (y as f64 + buoyancy * (gravity_attribute / 0.65)) as f32 * 0.75;
        }
        Vec3f::new(motion.x * friction, y, motion.z * friction)
    }

    /// Java `floatBoat`'s special transition from free fall into water. Java
    /// deliberately snaps the hull onto the water surface, but only when the
    /// proposed box is empty; doing it without that collision check clips a
    /// boat through slabs at the surface.
    ///
    /// Returns `true` when the snap was applied. The normal caller must still
    /// run [`Self::float_boat`] afterwards; this method only handles the
    /// transition branch which replaces Java's normal drag/gravity switch.
    pub fn enter_water_from_air<F, C>(
        &mut self,
        bounding_box: &mut BoundingBox,
        motion: &mut Vec3f,
        mut block_at: F,
        mut collides: C,
    ) -> bool
    where
        F: FnMut(i32, i32, i32) -> i32,
        C: FnMut(&BoundingBox) -> bool,
    {
        if self.old_status != Some(BoatStatus::InAir)
            || matches!(self.status, Some(BoatStatus::InAir | BoatStatus::OnLand))
        {
            return false;
        }

        self.water_level = bounding_box.max_y();
        let target_y = self.water_level_above(bounding_box, &mut block_at) - bounding_box.size_y() + 0.101;
        let mut target_box = *bounding_box;
        target_box.translate(0.0, target_y - bounding_box.min_y(), 0.0);

        if !collides(&target_box) {
            motion.y = 0.0;
            bounding_box.set_middle_y(target_y + bounding_box.size_y() / 2.0);
            self.last_yd = 0.0;
        }
        // Java always switches to IN_WATER after this transition, even if the
        // target box was obstructed.
        self.status = Some(BoatStatus::InWater);
        true
    }

    /// Java `getWaterLevelAbove` with the exact `lastYd` upper-bound logic.
    fn water_level_above<F>(&self, bounding_box: &BoundingBox, block_at: &mut F) -> f64
    where
        F: FnMut(i32, i32, i32) -> i32,
    {
        let min_x = bounding_box.min_x().floor() as i32;
        let max_x = bounding_box.max_x().ceil() as i32;
        let min_y = bounding_box.max_y().floor() as i32;
        let max_y = (bounding_box.max_y() - self.last_yd).ceil() as i32;
        let min_z = bounding_box.min_z().floor() as i32;
        let max_z = bounding_box.max_z().ceil() as i32;
        for y in min_y..max_y {
            let mut block_height = 0.0_f32;
            for x in min_x..max_x {
                for z in min_z..max_z {
                    block_height = block_height.max(logical_water_height(block_at(x, y, z)));
                }
            }
            if block_height < 1.0 {
                return y as f64 + block_height as f64;
            }
        }
        (max_y + 1) as f64
    }

    fn get_status<F>(&mut self, bounding_box: &BoundingBox, block_at: &mut F) -> BoatStatus
    where
        F: FnMut(i32, i32, i32) -> i32,
    {
        if let Some(status) = self.is_underwater(bounding_box, block_at) {
            self.water_level = bounding_box.max_y();
            return status;
        }
        if self.check_in_water(bounding_box, block_at) {
            return BoatStatus::InWater;
        }
        let friction = self.ground_friction(bounding_box, block_at);
        if friction > 0.0 {
            self.land_friction = friction;
            BoatStatus::OnLand
        } else {
            BoatStatus::InAir
        }
    }

    fn is_underwater<F>(&self, bounding_box: &BoundingBox, block_at: &mut F) -> Option<BoatStatus>
    where
        F: FnMut(i32, i32, i32) -> i32,
    {
        let max_y = bounding_box.max_y() + 0.001;
        let mut underwater = false;
        for x in bounding_box.min_x().floor() as i32..bounding_box.max_x().ceil() as i32 {
            for y in bounding_box.max_y().floor() as i32..max_y.ceil() as i32 {
                for z in bounding_box.min_z().floor() as i32..bounding_box.max_z().ceil() as i32 {
                    let height = logical_water_height(block_at(x, y, z));
                    if height <= 0.0 || max_y > y as f64 + height as f64 {
                        continue;
                    }
                    if height == 1.0 {
                        underwater = true;
                    } else {
                        return Some(BoatStatus::UnderFlowingWater);
                    }
                }
            }
        }
        underwater.then_some(BoatStatus::UnderWater)
    }

    fn check_in_water<F>(&mut self, bounding_box: &BoundingBox, block_at: &mut F) -> bool
    where
        F: FnMut(i32, i32, i32) -> i32,
    {
        self.water_level = f64::MIN;
        for x in bounding_box.min_x().floor() as i32..bounding_box.max_x().ceil() as i32 {
            for y in bounding_box.min_y().floor() as i32..(bounding_box.min_y() + 0.001).ceil() as i32 {
                for z in bounding_box.min_z().floor() as i32..bounding_box.max_z().ceil() as i32 {
                    let height = logical_water_height(block_at(x, y, z));
                    if height <= 0.0 {
                        continue;
                    }
                    let surface = y as f64 + height as f64;
                    self.water_level = self.water_level.max(surface);
                    if bounding_box.min_y() < surface {
                        return true;
                    }
                }
            }
        }
        false
    }

    fn ground_friction<F>(&self, bounding_box: &BoundingBox, block_at: &mut F) -> f32
    where
        F: FnMut(i32, i32, i32) -> i32,
    {
        let shape = BoundingBox::from_min_max(
            bounding_box.min_x(),
            bounding_box.min_y() - 0.001,
            bounding_box.min_z(),
            bounding_box.max_x(),
            bounding_box.min_y(),
            bounding_box.max_z(),
        );
        let x0 = shape.min_x().floor() as i32 - 1;
        let x1 = shape.max_x().ceil() as i32 + 1;
        let y0 = shape.min_y().floor() as i32 - 1;
        let y1 = shape.max_y().ceil() as i32 + 1;
        let z0 = shape.min_z().floor() as i32 - 1;
        let z1 = shape.max_z().ceil() as i32 + 1;
        let mut friction = 0.0;
        let mut count = 0;
        for x in x0..x1 {
            for z in z0..z1 {
                let edges = ((x == x0 || x == x1 - 1) as i32) + ((z == z0 || z == z1 - 1) as i32);
                if edges == 2 {
                    continue;
                }
                for y in y0..y1 {
                    if edges > 0 && (y == y0 || y == y1 - 1) {
                        continue;
                    }
                    let state = block_at(x, y, z);
                    let block = BlockState::from_java_id(state).block();
                    if block.is_some_and(|block| block.id() == "lily_pad") {
                        continue;
                    }
                    if BlockUtils::get_collision(state)
                        .is_some_and(|collision| collision.check_intersection_i(x, y, z, &shape))
                    {
                        friction += get_slipperiness(state);
                        count += 1;
                    }
                }
            }
        }
        if count == 0 {
            f32::NAN
        } else {
            friction / count as f32
        }
    }
}

fn logical_water_height(block_state: i32) -> f32 {
    get_water_height(block_state).min(8.0 / 9.0) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A real state, as the tests of a crate share their registries
    fn state(identifier: &str) -> i32 {
        crate::registry::Registries::load();
        crate::inventory::holder::block::block_state_id(identifier)
    }

    #[test]
    fn forward_boat_input_sets_both_paddles_and_uses_java_acceleration() {
        let mut boat = BoatVehicleComponent::default();
        let control = boat.control(90.0, (0.0, 1.0));
        assert!(control.motion.x.abs() < 1e-6);
        assert!((control.motion.z - 0.04).abs() < 1e-6);
        assert!(control.steers_left && control.steers_right);
    }

    #[test]
    fn underwater_status_uses_boat_top_not_its_center() {
        let falling = state("minecraft:water[level=8]");
        let mut boat = BoatVehicleComponent::default();
        let box_ = BoundingBox::new(0.5, 1.0, 0.5, 1.0, 1.0, 1.0);
        // Java caps a falling source to logical 8/9, which still covers this
        // boat's top face at y=1.5 and therefore selects its flowing-water
        // status rather than testing only the box centre.
        boat.update_status(&box_, |_, y, _| if y == 1 { falling } else { 0 });
        assert_eq!(boat.status, Some(BoatStatus::UnderFlowingWater));
    }

    #[test]
    fn underwater_float_uses_java_drag_and_buoyancy() {
        let mut boat = BoatVehicleComponent { status: Some(BoatStatus::UnderWater), ..Default::default() };
        let box_ = BoundingBox::new(0.0, 0.5, 0.0, 1.0, 1.0, 1.0);
        let motion = boat.float_boat(&box_, Vec3f::new(1.0, 0.0, 1.0), 0.04, 0.04);
        assert!((motion.x - 0.45).abs() < 1.0e-6);
        assert!((motion.z - 0.45).abs() < 1.0e-6);
        assert!(motion.y < 0.0 && motion.y > -0.04);
    }

    #[test]
    fn air_to_water_snaps_only_when_target_hull_is_empty() {
        let source = state("minecraft:water[level=0]");
        let mut boat = BoatVehicleComponent {
            old_status: Some(BoatStatus::InAir),
            status: Some(BoatStatus::InWater),
            ..Default::default()
        };
        let mut box_ = BoundingBox::new(0.5, 2.0, 0.5, 1.0, 1.0, 1.0);
        let mut motion = Vec3f::new(0.1, -0.3, 0.1);
        assert!(boat.enter_water_from_air(
            &mut box_,
            &mut motion,
            |_, y, _| if y == 2 { source } else { 0 },
            |_| false
        ));
        // Java uses the logical source-water height (8/9), then adds its
        // hard-coded 0.101 surface offset.
        assert!((box_.min_y() - (2.0 + 8.0 / 9.0 - 1.0 + 0.101)).abs() < 1.0e-6);
        assert_eq!(motion.y, 0.0);
        assert_eq!(boat.status, Some(BoatStatus::InWater));

        let mut blocked = BoatVehicleComponent {
            old_status: Some(BoatStatus::InAir),
            status: Some(BoatStatus::UnderWater),
            ..Default::default()
        };
        let mut blocked_box = BoundingBox::new(0.5, 2.0, 0.5, 1.0, 1.0, 1.0);
        let mut blocked_motion = Vec3f::new(0.0, -0.3, 0.0);
        blocked.enter_water_from_air(
            &mut blocked_box,
            &mut blocked_motion,
            |_, y, _| if y == 2 { source } else { 0 },
            |_| true,
        );
        assert_eq!(blocked_box, BoundingBox::new(0.5, 2.0, 0.5, 1.0, 1.0, 1.0));
        assert_eq!(blocked_motion.y, -0.3);
        assert_eq!(blocked.status, Some(BoatStatus::InWater));
    }
}
