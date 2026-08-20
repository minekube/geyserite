//! Glass pane and iron bars collision fix
//!
//! Ported from: org/geysermc/geyser/translator/collision/fixes/GlassPaneAndIronBarsCollision.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/collision/fixes/GlassPaneAndIronBarsCollision.java
//!
//! Panes/iron bars are 0.5 blocks thick on Bedrock but 0.5625 on Java when only 1 side is connected.

use crate::level::physics::{BoundingBox, Direction};
use crate::session::GeyserSession;
use crate::translator::collision::{BlockCollision, CollisionRemapperConfig};

/// Glass pane/iron bars facing value
///
/// Represents which sides are connected:
/// - 1 = north, 2 = east, 3 = south, 4 = west
/// - 5 = north+east, 6 = east+south, 7 = south+west, 8 = west+north
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaneFacing {
    None = 0,
    North = 1,
    East = 2,
    South = 3,
    West = 4,
    NorthEast = 5,
    EastSouth = 6,
    SouthWest = 7,
    WestNorth = 8,
}

/// Glass pane and iron bars collision fix
///
/// Pushes player opposite to the connected direction because panes/iron bars
/// are thicker on Java (0.5625) than Bedrock (0.5) when only 1 side is connected.
#[derive(Debug, Clone)]
pub struct GlassPaneAndIronBarsCollision {
    collision: BlockCollision,
    /// Which sides are connected
    facing: PaneFacing,
}

impl GlassPaneAndIronBarsCollision {
    /// Create a new glass pane/iron bars collision
    ///
    /// `north`, `east`, `south`, `west` indicate which sides are connected.
    pub fn new(boxes: Vec<BoundingBox>, north: bool, east: bool, south: bool, west: bool) -> Self {
        let facing = if north && east {
            PaneFacing::NorthEast
        } else if east && south {
            PaneFacing::EastSouth
        } else if south && west {
            PaneFacing::SouthWest
        } else if west && north {
            PaneFacing::WestNorth
        } else if north {
            PaneFacing::North
        } else if east {
            PaneFacing::East
        } else if south {
            PaneFacing::South
        } else if west {
            PaneFacing::West
        } else {
            PaneFacing::None
        };

        Self {
            collision: BlockCollision::new(boxes),
            facing,
        }
    }

    /// Correct player position for glass pane/iron bars collision
    ///
    /// Routes through `correct_position_with_fix` so `correct_position_with_block` below is
    /// actually invoked for each intersecting box - see `block_collision.rs`'s doc comment on
    /// `correct_position_with_fix`.
    pub fn correct_position(
        &self,
        session: &GeyserSession,
        x: i32,
        y: i32,
        z: i32,
        player_collision: &mut BoundingBox,
    ) {
        self.collision.correct_position_with_fix(
            session,
            x,
            y,
            z,
            player_collision,
            |block_collision, player_collision, ulp_x, ulp_z| {
                self.correct_position_with_block(block_collision, player_collision, ulp_x, ulp_z);
            },
        );
    }

    /// Block-specific correction: push opposite to connected direction
    ///
    /// We flip the direction since the facing indicates the block side
    /// the glass is connected to, not the direction to push.
    ///
    /// Uses ULP-aware push distances (0.0625 + ulp) for scale-aware collision.
    /// Ported from: GlassPaneAndIronBarsCollision.correctPosition() updated in be91861ca
    pub fn correct_position_with_block(
        &self,
        block_collision: &BoundingBox,
        player_collision: &mut BoundingBox,
        ulp_x: f64,
        ulp_z: f64,
    ) {
        let f = self.facing as u8;

        // East connected (2, 5, 6) → push West
        if f == 2 || f == 5 || f == 6 {
            block_collision.push_out_of_bounding_box(
                player_collision,
                Direction::West,
                0.0625 + ulp_x,
            );
        }

        // North connected (1, 5, 8) → push South
        if f == 1 || f == 5 || f == 8 {
            block_collision.push_out_of_bounding_box(
                player_collision,
                Direction::South,
                0.0625 + ulp_z,
            );
        }

        // South connected (3, 6, 7) → push North
        if f == 3 || f == 6 || f == 7 {
            block_collision.push_out_of_bounding_box(
                player_collision,
                Direction::North,
                0.0625 + ulp_z,
            );
        }

        // West connected (4, 7, 8) → push East
        if f == 4 || f == 7 || f == 8 {
            block_collision.push_out_of_bounding_box(
                player_collision,
                Direction::East,
                0.0625 + ulp_x,
            );
        }
    }

    /// Get the underlying block collision
    pub fn block_collision(&self) -> &BlockCollision {
        &self.collision
    }

    /// Collision remapper metadata, mirroring Java's `@CollisionRemapper(regex =
    /// "glass_pane$|iron_bars$", usesParams = true, passDefaultBoxes = true)` annotation on
    /// `GlassPaneAndIronBarsCollision.java`. Not yet wired to a live registry loader - see
    /// `lantern_collision.rs`'s module doc comment for what remains.
    pub fn collision_remapper() -> CollisionRemapperConfig {
        CollisionRemapperConfig::new("glass_pane$|iron_bars$")
            .with_params(true)
            .with_default_boxes(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ULP: f64 = 0.0001;

    #[test]
    fn test_east_connected_pushes_west() {
        // Only east connected -> PaneFacing::East -> push West.
        let pane = GlassPaneAndIronBarsCollision::new(
            vec![BoundingBox::new(0.5, 0.5, 0.5, 1.0, 1.0, 1.0)],
            false,
            true,
            false,
            false,
        );
        let block_box = BoundingBox::new(0.5, 0.5, 0.5, 1.0, 1.0, 1.0); // x range [0, 1]
        let mut player = BoundingBox::new(0.0, 0.5, 0.5, 0.1, 1.0, 1.0); // x spans [-0.05, 0.05]
        pane.correct_position_with_block(&block_box, &mut player, ULP, ULP);
        assert!(
            player.max_x() <= 0.0 + 1e-9,
            "east-connected pane should push player west, got max_x={}",
            player.max_x()
        );
    }

    #[test]
    fn test_northeast_connected_pushes_west_and_south() {
        // North+east connected -> PaneFacing::NorthEast -> push West AND South.
        let pane = GlassPaneAndIronBarsCollision::new(
            vec![BoundingBox::new(0.5, 0.5, 0.5, 1.0, 1.0, 1.0)],
            true,
            true,
            false,
            false,
        );
        let block_box = BoundingBox::new(0.5, 0.5, 0.5, 1.0, 1.0, 1.0); // [0,1] on x and z
        let mut player = BoundingBox::new(0.0, 0.5, 1.0, 0.1, 1.0, 0.1);
        // x spans [-0.05, 0.05], z spans [0.95, 1.05]
        pane.correct_position_with_block(&block_box, &mut player, ULP, ULP);
        assert!(
            player.max_x() <= 0.0 + 1e-9,
            "northeast pane should push player west, got max_x={}",
            player.max_x()
        );
        assert!(
            player.min_z() >= 1.0 - 1e-9,
            "northeast pane should push player south, got min_z={}",
            player.min_z()
        );
    }

    #[test]
    fn test_no_connections_does_not_push() {
        let pane = GlassPaneAndIronBarsCollision::new(
            vec![BoundingBox::new(0.5, 0.5, 0.5, 1.0, 1.0, 1.0)],
            false,
            false,
            false,
            false,
        );
        let block_box = BoundingBox::new(0.5, 0.5, 0.5, 1.0, 1.0, 1.0);
        let mut player = BoundingBox::new(0.0, 0.5, 0.5, 0.1, 1.0, 1.0);
        let original = player;
        pane.correct_position_with_block(&block_box, &mut player, ULP, ULP);
        assert_eq!(player, original, "no connected sides means no push");
    }

    #[test]
    fn test_collision_remapper() {
        let config = GlassPaneAndIronBarsCollision::collision_remapper();
        let re = regex::Regex::new(&config.regex).unwrap();
        assert!(config.uses_params);
        assert!(config.pass_default_boxes);
        assert!(re.is_match("glass_pane"));
        assert!(re.is_match("white_stained_glass_pane"));
        assert!(re.is_match("iron_bars"));
        assert!(!re.is_match("glass"));
    }
}
