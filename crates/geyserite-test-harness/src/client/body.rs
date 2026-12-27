//! How a player falls, walks, climbs, swims and glides on Bedrock. The server believes the client, so a
//! client that does not collide like a real one would prove nothing.

use std::collections::HashMap;

use bedrock_protocol_rs::packet::{PlayerAuthInputData as Input, PlayerAuthInputPacket};
use bedrock_protocol_rs::types::Vector3f;

use super::state::ClientState;

const STEP: f32 = 0.5625;
const HALF_WIDTH: f32 = 0.3;
/// Two boxes that touch do not collide
const TOLERANCE: f32 = 1e-5;

/// The lowest and the highest corner
pub type Shape = [f32; 6];

const CUBE: Shape = [0.0, 0.0, 0.0, 1.0, 1.0, 1.0];

/// What a player holds down
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Keys {
    pub forward: bool,
    pub jump: bool,
    pub sneak: bool,
    pub sprint: bool,
}

impl Keys {
    pub const NONE: Self = Self { forward: false, jump: false, sneak: false, sprint: false };
    pub const WALK: Self = Self { forward: true, ..Self::NONE };
    pub const JUMP: Self = Self { jump: true, ..Self::NONE };
    pub const SNEAK: Self = Self { sneak: true, ..Self::NONE };
}

#[derive(Default)]
pub struct Body {
    pub keys: Keys,
    pub pitch: f32,
    /// How many ticks the keys are still held
    pub ticks: u32,
    /// Of the next tick
    pub velocity: Vector3f,
    pub on_ground: bool,
    pub glides: bool,
    /// Blocks that look different than their name says, by where they are
    pub shapes: HashMap<(i32, i32, i32), Vec<Shape>>,
    previous: Keys,
    /// Highest feet since somebody looked
    pub highest: f32,
}

/// Something a player is in or on
#[derive(Clone, Copy, PartialEq)]
enum Medium {
    Air,
    Water,
    Ladder,
    PowderSnow,
}

impl Body {
    fn shapes_at(&self, state: &ClientState, at: (i32, i32, i32)) -> Vec<Shape> {
        if let Some(shapes) = self.shapes.get(&at) {
            return shapes.clone();
        }
        match state.block(at.0, at.1, at.2).unwrap_or("minecraft:air") {
            "minecraft:air"
            | "minecraft:water"
            | "minecraft:flowing_water"
            | "minecraft:bubble_column"
            | "minecraft:powder_snow"
            | "minecraft:short_grass"
            | "minecraft:fire"
            | "minecraft:golden_rail" => vec![],
            // The model of a ladder on the south side of a block
            "minecraft:ladder" => vec![[0.0, 0.0, 0.0, 1.0, 1.0, 0.1875]],
            "minecraft:soul_sand" => vec![[0.0, 0.0, 0.0, 1.0, 0.875, 1.0]],
            "minecraft:honey_block" => vec![[0.0625, 0.0, 0.0625, 0.9375, 0.9375, 0.9375]],
            "minecraft:turtle_egg" => vec![[0.2, 0.0, 0.2, 0.8, 0.45, 0.8]],
            "minecraft:bed" => vec![[0.0, 0.0, 0.0, 1.0, 0.5625, 1.0]],
            _ => vec![CUBE],
        }
    }

    fn height(&self) -> f32 {
        match () {
            () if self.glides => 0.6,
            () if self.keys.sneak => 1.5,
            () => 1.8,
        }
    }

    fn boxes(&self, state: &ClientState, area: &Shape) -> Vec<Shape> {
        let range = |axis: usize| area[axis].floor() as i32 - 1..=area[axis + 3].floor() as i32 + 1;
        let mut boxes = Vec::new();
        for (x, y, z) in range(0).flat_map(|x| range(1).flat_map(move |y| range(2).map(move |z| (x, y, z)))) {
            for shape in self.shapes_at(state, (x, y, z)) {
                let at = [x as f32, y as f32, z as f32];
                boxes.push(std::array::from_fn(|i| shape[i] + at[i % 3]));
            }
        }
        boxes
    }

    fn box_at(&self, feet: [f32; 3]) -> Shape {
        let [x, y, z] = feet;
        [x - HALF_WIDTH, y, z - HALF_WIDTH, x + HALF_WIDTH, y + self.height(), z + HALF_WIDTH]
    }

    /// Whether the player would be in a block
    pub fn fits(&self, state: &ClientState, feet: [f32; 3]) -> bool {
        let own = self.box_at(feet);
        self.boxes(state, &own)
            .iter()
            .all(|other| (0..3).any(|i| own[i + 3] <= other[i] + TOLERANCE || own[i] >= other[i + 3] - TOLERANCE))
    }

    /// Moves as far as the blocks allow.
    fn collide(&self, state: &ClientState, feet: [f32; 3], movement: [f32; 3]) -> [f32; 3] {
        let mut own = self.box_at(feet);
        let mut area = own;
        for i in 0..3 {
            area[i] += movement[i].min(0.0);
            area[i + 3] += movement[i].max(0.0);
        }
        let boxes = self.boxes(state, &area);
        let mut moved = [0.0; 3];
        let sides = if movement[0].abs() < movement[2].abs() { [1, 2, 0] } else { [1, 0, 2] };
        for axis in sides {
            let mut by = movement[axis];
            for other in &boxes {
                let is_in_the_way = (0..3)
                    .filter(|i| *i != axis)
                    .all(|i| own[i + 3] > other[i] + TOLERANCE && own[i] < other[i + 3] - TOLERANCE);
                if !is_in_the_way {
                    continue;
                }
                if by > 0.0 && own[axis + 3] <= other[axis] + TOLERANCE {
                    by = by.min((other[axis] - own[axis + 3]).max(0.0));
                } else if by < 0.0 && own[axis] >= other[axis + 3] - TOLERANCE {
                    by = by.max((other[axis + 3] - own[axis]).min(0.0));
                }
            }
            own[axis] += by;
            own[axis + 3] += by;
            moved[axis] = by;
        }
        moved
    }

    fn step(&self, state: &ClientState, feet: [f32; 3], movement: [f32; 3]) -> [f32; 3] {
        let moved = self.collide(state, feet, movement);
        let length = |it: [f32; 3]| it[0].hypot(it[2]);
        let lands = moved[1] != movement[1] && movement[1] < 0.0;
        if length(moved) >= length(movement) - TOLERANCE || !(self.on_ground || lands) {
            return moved;
        }
        let up = self.collide(state, feet, [0.0, STEP, 0.0]);
        let above = [feet[0], feet[1] + up[1], feet[2]];
        let over = self.collide(state, above, [movement[0], 0.0, movement[2]]);
        if length(over) <= length(moved) + TOLERANCE {
            return moved;
        }
        let end = [above[0] + over[0], above[1], above[2] + over[2]];
        let down = self.collide(state, end, [0.0, -up[1], 0.0]);
        [over[0], up[1] + down[1], over[2]]
    }

    fn medium(&self, state: &ClientState, feet: [f32; 3]) -> Medium {
        let [x, y, z] = feet.map(|it| it.floor() as i32);
        match state.block(x, y, z) {
            Some("minecraft:water" | "minecraft:flowing_water" | "minecraft:bubble_column") => Medium::Water,
            Some("minecraft:ladder") => Medium::Ladder,
            Some("minecraft:powder_snow") => Medium::PowderSnow,
            _ => Medium::Air,
        }
    }

    /// Plays a tick and writes it into the input.
    pub fn tick(&mut self, state: &mut ClientState, input: &mut PlayerAuthInputPacket) {
        if self.ticks == 0 {
            self.keys = Keys { sneak: self.keys.sneak, ..Keys::NONE };
        }
        self.ticks = self.ticks.saturating_sub(1);
        self.press(input);
        let keys = self.keys;
        let at = state.feet();
        let feet = [at.x, at.y, at.z];
        let block = |y: f32| state.block(at.x.floor() as i32, y.floor() as i32, at.z.floor() as i32).unwrap_or("");
        let below = block(at.y - 0.5);
        let medium = self.medium(state, feet);
        let mut velocity = [self.velocity.x, self.velocity.y, self.velocity.z];

        if keys.jump && medium == Medium::Water {
            velocity[1] += 0.04;
        } else if keys.jump && self.on_ground {
            velocity[1] = if below == "minecraft:honey_block" { 0.21 } else { 0.42 };
            if keys.sprint {
                velocity[0] -= state.yaw.to_radians().sin() * 0.2;
                velocity[2] += state.yaw.to_radians().cos() * 0.2;
            }
            input.input_data.insert(Input::StartJumping);
        }

        if self.glides {
            self.glide(&mut velocity, state.yaw);
        }
        let slipperiness: f32 = match below {
            _ if !self.on_ground => 1.0,
            "minecraft:ice" | "minecraft:packed_ice" => 0.98,
            "minecraft:blue_ice" => 0.989,
            "minecraft:slime" => 0.8,
            _ => 0.6,
        };
        let sprint = if keys.sprint { 1.3 } else { 1.0 };
        let speed = match medium {
            Medium::Water => 0.02,
            _ if self.on_ground => 0.1 * sprint * 0.216 / slipperiness.powi(3),
            _ => 0.02 * sprint,
        };
        if keys.forward && !self.glides {
            let speed = speed * 0.98 * if keys.sneak { 0.3 } else { 1.0 };
            velocity[0] -= state.yaw.to_radians().sin() * speed;
            velocity[2] += state.yaw.to_radians().cos() * speed;
        }
        if medium == Medium::Ladder {
            velocity[0] = velocity[0].clamp(-0.15, 0.15);
            velocity[2] = velocity[2].clamp(-0.15, 0.15);
            velocity[1] = velocity[1].max(if keys.sneak { 0.0 } else { -0.15 });
        }

        let movement = if medium == Medium::PowderSnow {
            let slow = [velocity[0] * 0.9, velocity[1] * 1.5, velocity[2] * 0.9];
            velocity = [0.0; 3];
            slow
        } else {
            velocity
        };
        let moved = self.step(state, feet, movement);
        let end = [feet[0] + moved[0], feet[1] + moved[1], feet[2] + moved[2]];
        let vertical = (moved[1] - movement[1]).abs() > TOLERANCE;
        let horizontal = (0..3).step_by(2).any(|i| (moved[i] - movement[i]).abs() > TOLERANCE);
        self.on_ground = vertical && movement[1] < 0.0;
        for i in [0, 2] {
            if (moved[i] - movement[i]).abs() > TOLERANCE {
                velocity[i] = 0.0;
            }
        }
        if vertical {
            let bounces = self.on_ground && !keys.sneak && {
                let y = (end[1] - 0.2).floor() as i32;
                state.block(end[0].floor() as i32, y, end[2].floor() as i32) == Some("minecraft:slime")
            };
            velocity[1] = if bounces { -velocity[1] } else { 0.0 };
        }
        if medium == Medium::Ladder && (horizontal || keys.jump) {
            velocity[1] = 0.2;
        }
        self.slow_down(&mut velocity, medium, slipperiness);
        if self.on_ground && matches!(below, "minecraft:soul_sand" | "minecraft:honey_block") {
            velocity[0] *= 0.4;
            velocity[2] *= 0.4;
        }
        if self.on_ground && self.glides {
            self.glides = false;
            input.input_data.insert(Input::StopGliding);
        }
        if state.block(end[0].floor() as i32, end[1].floor() as i32, end[2].floor() as i32)
            == Some("minecraft:bubble_column")
        {
            velocity[1] = (velocity[1] + 0.06).min(0.7);
        }

        (state.position.x, state.position.z) = (end[0], end[2]);
        // The same feet give the same eyes, or the server sees a movement
        if moved[1] != 0.0 {
            state.position.y = end[1] + super::EYES;
        }
        self.velocity = Vector3f::new(velocity[0], velocity[1], velocity[2]);
        self.highest = self.highest.max(end[1]);
        input.delta = (velocity[0], velocity[1], velocity[2]);
        set(input, Input::VerticalCollision, vertical);
        set(input, Input::HorizontalCollision, horizontal);
    }

    fn slow_down(&self, velocity: &mut [f32; 3], medium: Medium, slipperiness: f32) {
        match medium {
            _ if self.glides => {}
            Medium::Water => {
                *velocity = velocity.map(|it| it * 0.8);
                velocity[1] -= 0.005;
            }
            _ => {
                velocity[1] = (velocity[1] - 0.08) * 0.98;
                velocity[0] *= slipperiness * 0.91;
                velocity[2] *= slipperiness * 0.91;
            }
        }
    }

    /// The formula of the elytra
    fn glide(&self, velocity: &mut [f32; 3], yaw: f32) {
        let (pitch, yaw) = (self.pitch.to_radians(), yaw.to_radians());
        let look = [-yaw.sin() * pitch.cos(), -pitch.sin(), yaw.cos() * pitch.cos()];
        let look_length = look[0].hypot(look[2]);
        let speed = velocity[0].hypot(velocity[2]);
        let lift = pitch.cos() * pitch.cos();
        velocity[1] += 0.08 * (-1.0 + lift * 0.75);
        if velocity[1] < 0.0 && look_length > 0.0 {
            let gained = velocity[1] * -0.1 * lift;
            velocity[0] += look[0] * gained / look_length;
            velocity[1] += gained;
            velocity[2] += look[2] * gained / look_length;
        }
        if pitch < 0.0 && look_length > 0.0 {
            let gained = speed * -pitch.sin() * 0.04;
            velocity[0] -= look[0] * gained / look_length;
            velocity[1] += gained * 3.2;
            velocity[2] -= look[2] * gained / look_length;
        }
        if look_length > 0.0 {
            velocity[0] += (look[0] / look_length * speed - velocity[0]) * 0.1;
            velocity[2] += (look[2] / look_length * speed - velocity[2]) * 0.1;
        }
        *velocity = [velocity[0] * 0.99, velocity[1] * 0.98, velocity[2] * 0.99];
    }

    /// The keys as the client sends them
    fn press(&mut self, input: &mut PlayerAuthInputPacket) {
        let (keys, before) = (self.keys, std::mem::replace(&mut self.previous, self.keys));
        if keys.forward {
            input.motion = (0.0, 1.0);
            input.input_data.insert(Input::Up);
        }
        if keys.jump {
            input.input_data.extend([Input::Jumping, Input::JumpDown, Input::WantUp]);
        }
        if keys.sneak {
            input.input_data.extend([Input::Sneaking, Input::SneakDown, Input::WantDown]);
        }
        if keys.sprint {
            input.input_data.extend([Input::Sprinting, Input::SprintDown]);
        }
        for (is, was, start, stop) in [
            (keys.sneak, before.sneak, Input::StartSneaking, Input::StopSneaking),
            (keys.sprint, before.sprint, Input::StartSprinting, Input::StopSprinting),
        ] {
            if is != was {
                input.input_data.insert(if is { start } else { stop });
            }
        }
    }
}

fn set(input: &mut PlayerAuthInputPacket, flag: Input, is_set: bool) {
    if is_set {
        input.input_data.insert(flag);
    } else {
        input.input_data.remove(&flag);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(body: &mut Body, state: &mut ClientState, keys: Keys, ticks: u32) {
        (body.keys, body.ticks) = (keys, ticks);
        for _ in 0..ticks {
            body.tick(state, &mut PlayerAuthInputPacket::new());
        }
    }

    /// A floor below the height 0, and a player who stands on it
    fn standing() -> (Body, ClientState) {
        let mut body = Body::default();
        for (x, z) in (-9..9).flat_map(|x| (-9..9).map(move |z| (x, z))) {
            body.shapes.insert((x, -1, z), vec![CUBE]);
        }
        let mut state = ClientState::default();
        state.position = Vector3f::new(0.5, super::super::EYES, 0.5);
        play(&mut body, &mut state, Keys::NONE, 2);
        assert!(body.on_ground);
        (body, state)
    }

    #[test]
    fn a_player_walks_and_jumps_like_in_the_game() {
        let (mut body, mut state) = standing();
        play(&mut body, &mut state, Keys::WALK, 40);
        // 4.317 blocks per second
        assert!((state.feet().z - 0.5 - 8.4).abs() < 0.3, "walked to {}", state.feet().z);
        let (mut body, mut state) = standing();
        body.highest = 0.0;
        play(&mut body, &mut state, Keys::JUMP, 1);
        play(&mut body, &mut state, Keys::NONE, 13);
        assert!((body.highest - 1.2522).abs() < 0.001, "jumped {}", body.highest);
        assert!(body.on_ground && state.feet().y.abs() < 1e-5);
    }

    #[test]
    fn walls_stop_a_player_who_steps_on_low_blocks() {
        let (mut body, mut state) = standing();
        body.shapes.insert((0, 0, 2), vec![[0.0, 0.0, 0.0, 1.0, 0.5, 1.0]]);
        body.shapes.insert((0, 0, 4), vec![CUBE]);
        play(&mut body, &mut state, Keys::WALK, 9);
        assert!((state.feet().y - 0.5).abs() < 1e-5);
        play(&mut body, &mut state, Keys::WALK, 30);
        assert!(state.feet().y.abs() < 1e-5 && (state.feet().z - 3.7).abs() < 1e-5);
    }
}
