//! Where the client's 0/0 is, and when it moves

use super::Shift;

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
pub fn choose([x, z]: Horizontal, taken: &[Horizontal]) -> Option<Shift> {
    if !x.is_finite() || !z.is_finite() {
        return None;
    }
    let real = [x, z].map(|it| it.clamp(-END_OF_WORLD, END_OF_WORLD));
    let is_free = |offset: &Shift| {
        let [x, _, z] = offset.inverse().point([real[0], 0.0, real[1]]);
        taken.iter().all(|other| distance([x, z], *other) >= SEPARATION)
    };
    let home = (distance(real, [0.0, 0.0]) <= NEAR).then_some(Shift::NONE);
    let [chunk_x, chunk_z] = real.map(|it| (it / 16.0).floor() as i32);
    let moved = PLACES.map(|(x, z)| Shift::of_chunks(chunk_x - x / 16, chunk_z - z / 16));
    home.into_iter().chain(moved).find(is_free)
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
