//! Ported from: org/geysermc/geyser/translator/collision/fixes/GlassPaneAndBarsCollision.java

use super::super::block_collision::TouchedBox;
use crate::level::block::BlockState;
use crate::level::physics::Direction;

/// The end of a pane is 0.5625 blocks away on Java but 0.5 on Bedrock, if only one side or two
/// neighboring sides are connected
#[derive(Debug, Clone, Copy)]
pub(in crate::translator::collision) struct GlassPaneAndBarsCollision {
    /// The connected sides, at most two of them
    connected: [Option<Direction>; 2],
}

impl GlassPaneAndBarsCollision {
    pub fn new(state: BlockState) -> Self {
        use Direction::{East, North, South, West};
        let is_connected = |side| {
            state.is_true(match side {
                North => "north",
                East => "east",
                South => "south",
                _ => "west",
            })
        };
        let corner = [(North, East), (East, South), (South, West), (West, North)]
            .into_iter()
            .find(|(first, second)| is_connected(*first) && is_connected(*second));
        let connected = match corner {
            Some((first, second)) => [Some(first), Some(second)],
            None => [[North, East, South, West].into_iter().find(|side| is_connected(*side)), None],
        };
        Self { connected }
    }

    pub fn push(self, mut touched: TouchedBox) {
        // Away from the side it's connected to. East and west are first in Java.
        let is_connected = |side| self.connected.contains(&Some(side));
        if is_connected(Direction::East) {
            touched.push(Direction::West, 0.0625 + touched.ulp_x);
        }
        if is_connected(Direction::North) {
            touched.push(Direction::South, 0.0625 + touched.ulp_z);
        }
        if is_connected(Direction::South) {
            touched.push(Direction::North, 0.0625 + touched.ulp_z);
        }
        if is_connected(Direction::West) {
            touched.push(Direction::East, 0.0625 + touched.ulp_x);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::translator::collision::block_collision::tests::{assert_near, full_block, push};

    fn bars(name: &str, connected: &[&str]) -> crate::translator::collision::BlockCollision {
        let sides = ["north", "east", "south", "west"]
            .map(|side| (side, if connected.contains(&side) { "true" } else { "false" }));
        full_block(name, &sides)
    }

    fn pane(connected: &[&str]) -> crate::translator::collision::BlockCollision {
        bars("glass_pane", connected)
    }

    #[test]
    fn a_pane_pushes_away_from_its_connected_side() {
        let player = push(&pane(&["east"]), [-0.55, 0.0, 0.2], [0.05, 1.8, 0.8]);
        assert!(player.max_x() <= 0.0, "{}", player.max_x());
    }

    #[test]
    fn all_kinds_of_bars_push_like_a_pane() {
        for name in ["red_stained_glass_pane", "iron_bars", "copper_bars", "waxed_oxidized_copper_bars"] {
            let player = push(&bars(name, &["east"]), [-0.55, 0.0, 0.2], [0.05, 1.8, 0.8]);
            assert!(player.max_x() <= 0.0, "{name}: {}", player.max_x());
        }
    }

    #[test]
    fn a_corner_pushes_away_from_both_sides() {
        let player = push(&pane(&["north", "east"]), [-0.55, 0.0, 0.95], [0.05, 1.8, 1.55]);
        assert!(player.max_x() <= 0.0, "{}", player.max_x());
        assert!(player.min_z() >= 1.0, "{}", player.min_z());
    }

    #[test]
    fn a_pane_without_connections_does_not_push() {
        let player = push(&pane(&[]), [-0.55, 0.0, 0.2], [0.05, 1.8, 0.8]);
        assert_near(player.max_x(), 0.05);
    }
}
