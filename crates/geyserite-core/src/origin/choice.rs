//! Where the client's 0/0 is and which heights it sees, and when that moves
//!
//! No Java counterpart: Geyser always shows the client the real positions.

use super::Shift;
use crate::level::{BedrockDimension, JavaDimension};

/// So far from its 0/0 the client may get. A `f32` has steps of 1/1024 blocks here, which nobody sees. Players
/// notice the steps from about 1/128 on.
pub const LIMIT: f64 = 16_384.0;

/// So close to the real 0/0 nothing is moved, and the client shows the right coordinates. It is half the limit, so
/// that somebody who walks back and forth doesn't have the world loaded again and again.
pub const NEAR: f64 = 8_192.0;

/// After a move the player is at least this far from where the client thought they were. So the old and the new chunks
/// are never the same ones, and what the client sent before it knew of the move can be told from what it sent after.
pub const SEPARATION: f64 = 2_048.0;

/// Where in the world of the client the player can be after a move. With so many one is always free.
const PLACES: [(i32, i32); 5] = [(0, 0), (4_096, 0), (-4_096, 0), (0, 4_096), (0, -4_096)];

/// The coordinates of a world end at 30,000,000
const END_OF_WORLD: f64 = 30_000_000.0;

type Horizontal = [f64; 2];

/// What to subtract for a player at this position of the server. `taken` are the positions that the client may still
/// think it is at.
///
/// Gives nothing for a position that is none.
pub fn choose(real: Horizontal, taken: &[Horizontal]) -> Option<Shift> {
    let real = in_world(real)?;
    let home = (distance(real, [0.0, 0.0]) <= NEAR).then_some(Shift::NONE);
    let [chunk_x, chunk_z] = real.map(|it| (it / 16.0).floor() as i32);
    let moved = PLACES.map(|(x, z)| Shift::of_chunks(chunk_x - x / 16, chunk_z - z / 16));
    home.into_iter().chain(moved).find(|offset| is_free(*offset, real, taken))
}

/// The same for a player who only needs other heights, and otherwise is where the server has them if that is free
pub fn choose_beside(real: Horizontal, taken: &[Horizontal]) -> Option<Shift> {
    let real = in_world(real)?;
    let moved = PLACES.map(|(x, z)| Shift::of_chunks(-x / 16, -z / 16));
    moved.into_iter().find(|offset| is_free(*offset, real, taken))
}

fn in_world(real: Horizontal) -> Option<Horizontal> {
    real.iter().all(|it| it.is_finite()).then(|| real.map(|it| it.clamp(-END_OF_WORLD, END_OF_WORLD)))
}

fn is_free(offset: Shift, real: Horizontal, taken: &[Horizontal]) -> bool {
    let [x, _, z] = offset.inverse().point([real[0], 0.0, real[1]]);
    taken.iter().all(|other| distance([x, z], *other) >= SEPARATION)
}

/// Whether the client has to get another 0/0 before the player goes on
pub fn is_too_far(client: Horizontal) -> bool {
    distance(client, [0.0, 0.0]) > LIMIT
}

/// Whether a teleport is a good moment for another 0/0, as the client needs all chunks again anyway
pub fn is_worth_it(offset: Shift, from: Horizontal, to: Horizontal) -> bool {
    let [x, _, z] = offset.point([to[0], 0.0, to[1]]);
    let could_go_home = !offset.is_none() && distance([x, z], [0.0, 0.0]) <= NEAR;
    distance(from, to) >= SEPARATION && (could_go_home || distance(to, [0.0, 0.0]) > NEAR)
}

/// The longer one of both axes, as chunks load in a square
pub fn distance(from: Horizontal, to: Horizontal) -> f64 {
    (from[0] - to[0]).abs().max((from[1] - to[1]).abs())
}

/// So close to the end of what the client can show, it gets other heights. A smaller window has less of it.
const MARGIN: f64 = 64.0;
/// The nether of the client ends at its roof, and nobody has to see more of it before they are on top of that
const ROOF_MARGIN: f64 = 2.0;

/// Whether the client has to get other heights
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Need {
    No,
    /// Before the player gets much farther
    Soon,
    /// The player is nearly where the client has no world, or already there
    Now,
}

/// The heights of a world that is taller than what the client can show, and the window that it can
///
/// The idea comes from Hauteur, https://github.com/MaxLananas/MyHauteur: the window stands still until the player gets
/// near its end, and then the player is in the middle of it again. So somebody who goes up and down a bit doesn't have
/// the world loaded again and again.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Heights {
    /// The offsets, in sections, with which the client sees the lowest and the highest block. One of them can be 0.
    lowest: i32,
    highest: i32,
    /// The window in the world of the client, without its upper end
    bottom: f64,
    top: f64,
    has_roof: bool,
}

impl Heights {
    /// Nothing if the client can show the whole world
    pub fn new(world: &JavaDimension, client: BedrockDimension) -> Option<Self> {
        let lowest = (world.min_y - client.min_y).min(0) >> 4;
        let highest = (world.min_y + world.height - client.max_y()).max(0) >> 4;
        let [bottom, top] = [client.min_y, client.max_y()].map(f64::from);
        let has_roof = !client.do_upper_height_warn;
        (lowest != highest).then_some(Self { lowest, highest, bottom, top, has_roof })
    }

    /// Whether the client can show something at this height, where the client has it
    pub fn shows(&self, y: i32) -> bool {
        (self.bottom..self.top).contains(&f64::from(y))
    }

    fn margin(&self) -> f64 {
        MARGIN.min((self.top - self.bottom) / 4.0)
    }

    fn upper_margin(&self, sections: i32) -> f64 {
        if self.has_roof && sections == 0 {
            ROOF_MARGIN
        } else {
            self.margin()
        }
    }

    /// What a player at this height of the server needs if the client has this offset now
    pub fn need(&self, sections: i32, real: f64) -> Need {
        let y = real - f64::from(sections * 16);
        // It only counts if the client could see more in this direction
        let need = |can_move, room: f64, margin: f64| match can_move {
            true if room < margin / 2.0 => Need::Now,
            true if room < margin => Need::Soon,
            _ => Need::No,
        };
        let above = need(sections < self.highest, self.top - y, self.upper_margin(sections));
        above.max(need(sections > self.lowest, y - self.bottom, self.margin()))
    }

    /// The best offset for a player at this height, in sections. It is none as long as they have some way to go until
    /// they need another one, as then everything is as without the option.
    pub fn best(&self, real: f64) -> i32 {
        let half = (self.top - self.bottom) / 2.0;
        let way = (half - self.margin()) / 2.0;
        // The usual nether ends at its roof, so nobody below that ever needs other heights
        let way_to_top = if self.has_roof { 0.0 } else { way };
        let is_below_top = self.highest == 0 || real <= self.top - self.upper_margin(0) - way_to_top;
        let is_above_bottom = self.lowest == 0 || real >= self.bottom + self.margin() + way;
        if is_below_top && is_above_bottom {
            return 0;
        }
        let in_the_middle = ((real - self.bottom - half) / 16.0).round() as i32;
        in_the_middle.clamp(self.lowest, self.highest)
    }
}
