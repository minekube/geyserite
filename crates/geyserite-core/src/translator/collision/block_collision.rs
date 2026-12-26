//! The boxes of a block, and how they move a player out of it
//!
//! Ported from: org/geysermc/geyser/translator/collision/BlockCollision.java
//! Ported from: org/geysermc/geyser/translator/collision/CollisionRemapper.java
//! Ported from: org/geysermc/geyser/translator/collision/OtherCollision.java
//! Ported from: org/geysermc/geyser/translator/collision/SolidCollision.java

use std::borrow::Cow;

use super::fixes::{
    BellCollision, ChestCollision, ConduitCollision, DoorCollision, EndPortalCollision,
    GlassPaneAndBarsCollision, LanternCollision, ScaffoldingCollision, SeaPickleCollision,
    TrapdoorCollision, TurtleEggCollision,
};
use crate::level::block::BlockState;
use crate::level::physics::{Axis, BoundingBox, Direction, COLLISION_TOLERANCE};
use crate::session::GeyserSession;

/// How far a side of a box can push the player away at most
const PUSH_AWAY_TOLERANCE: f64 = COLLISION_TOLERANCE * 1.1;

/// The boxes of a block state, relative to the position of the block
#[derive(Debug, Clone)]
pub struct BlockCollision {
    boxes: Cow<'static, [BoundingBox]>,
    fix: Option<CollisionFix>,
    is_solid: bool,
}

/// A block that differs between Java and Bedrock. In Java these are the subclasses.
#[derive(Debug, Clone, Copy)]
enum CollisionFix {
    Bell(BellCollision),
    Chest(ChestCollision),
    Conduit(ConduitCollision),
    Door(DoorCollision),
    EndPortal(EndPortalCollision),
    GlassPane(GlassPaneAndBarsCollision),
    Lantern(LanternCollision),
    Scaffolding(ScaffoldingCollision),
    SeaPickle(SeaPickleCollision),
    Trapdoor(TrapdoorCollision),
    TurtleEgg(TurtleEggCollision),
}

impl CollisionFix {
    /// The names are the patterns of `@CollisionRemapper` on the Java classes
    fn of(state: BlockState) -> Option<Self> {
        Some(match state.block()?.id() {
            "bell" => Self::Bell(BellCollision::new(state)),
            "chest" => Self::Chest(ChestCollision),
            "conduit" => Self::Conduit(ConduitCollision),
            "end_portal_frame" => Self::EndPortal(EndPortalCollision::new(state)),
            "lantern" | "soul_lantern" => Self::Lantern(LanternCollision::new(state)),
            "scaffolding" => Self::Scaffolding(ScaffoldingCollision::new(state)),
            "sea_pickle" => Self::SeaPickle(SeaPickleCollision),
            "turtle_egg" => Self::TurtleEgg(TurtleEggCollision::new(state)),
            name if name.ends_with("_door") => Self::Door(DoorCollision::new(state)?),
            name if name.ends_with("_trapdoor") => Self::Trapdoor(TrapdoorCollision::new(state)?),
            name if name.ends_with("copper_lantern") => {
                Self::Lantern(LanternCollision::new(state))
            }
            name if ["glass_pane", "iron_bars", "copper_bars"].iter().any(|end| name.ends_with(end)) => {
                Self::GlassPane(GlassPaneAndBarsCollision::new(state))
            }
            _ => return None,
        })
    }
}

/// A box the player is in or right next to, given to a [`CollisionFix`]
pub(super) struct TouchedBox<'a> {
    /// The box at its place in the world
    pub block: BoundingBox,
    pub player: &'a mut BoundingBox,
    /// The Y position of the block
    pub block_y: i32,
    /// The upper bound for floating point errors
    pub ulp_x: f64,
    pub ulp_z: f64,
}

impl TouchedBox<'_> {
    pub fn push(&mut self, direction: Direction, max_distance: f64) {
        self.block.push_out_of_bounding_box(self.player, direction, max_distance);
    }
}

impl BlockCollision {
    pub fn new(boxes: Vec<BoundingBox>) -> Self {
        Self { boxes: boxes.into(), fix: None, is_solid: false }
    }

    /// A collision that is known from the start on, so looking it up copies no boxes. `differing` is the
    /// state if it differs in Bedrock.
    pub(crate) fn known(
        boxes: &'static [BoundingBox],
        differing: Option<BlockState>,
        is_solid: bool,
    ) -> Self {
        Self { boxes: Cow::Borrowed(boxes), fix: differing.and_then(CollisionFix::of), is_solid }
    }

    /// The collision of a block state with the boxes the mappings have for it, `None` if a player
    /// can walk through it. The table is made from this.
    ///
    /// Ported from: `CollisionRegistryLoader.instantiateCollision`
    #[cfg(test)]
    pub(crate) fn for_state(
        state: BlockState,
        default_boxes: Vec<BoundingBox>,
        is_full_block: bool,
    ) -> Option<Self> {
        // The mappings have no boxes for these because it depends on the block entity
        if state.block().is_some_and(|block| block.id().ends_with("shulker_box")) {
            let full_block = Self::new(vec![BoundingBox::new(0.5, 0.5, 0.5, 1.0, 1.0, 1.0)]);
            return Some(Self { is_solid: true, ..full_block });
        }
        let fix = CollisionFix::of(state);
        if fix.is_none() && default_boxes.is_empty() {
            return None;
        }
        let is_solid = is_full_block && fix.is_none();
        Some(Self { boxes: default_boxes.into(), fix, is_solid })
    }

    #[cfg(test)]
    pub(crate) fn differs_in_bedrock(&self) -> bool {
        self.fix.is_some()
    }

    /// Whether this is a full block without anything special
    ///
    /// Ported from: `instanceof SolidCollision`
    pub fn is_solid(&self) -> bool {
        self.is_solid
    }

    pub fn bounding_boxes(&self) -> &[BoundingBox] {
        &self.boxes
    }

    pub fn is_scaffolding(&self) -> bool {
        matches!(self.fix, Some(CollisionFix::Scaffolding(_)))
    }

    /// How far to push a teleport up, if the player is on this block on Java but in it on Bedrock
    pub fn push_up_for_teleport(&self) -> f64 {
        match self.fix {
            Some(CollisionFix::Chest(chest)) => chest.push_up_for_teleport(),
            Some(CollisionFix::TurtleEgg(eggs)) => eggs.push_up_for_teleport(),
            _ => 0.0,
        }
    }

    /// Silently moves the box of the player out of the block
    pub fn correct_position(
        &self,
        session: &GeyserSession,
        x: i32,
        y: i32,
        z: i32,
        player: &mut BoundingBox,
    ) {
        match self.fix {
            Some(CollisionFix::Scaffolding(scaffolding)) => {
                scaffolding.correct_position(self, session, (x, y, z), player);
            }
            Some(CollisionFix::Chest(chest)) => {
                self.push_out(x, y, z, player);
                chest.correct_position(self, session, (x, y, z), player);
            }
            _ => self.push_out(x, y, z, player),
        }
    }

    /// Due to floating point errors, or because the block differs between the editions, the player
    /// can be slightly in the block. Java's NoCheatPlus even wants a small gap to it. But players
    /// who really are in a block stay there, so this only pushes them a very small distance.
    ///
    /// Ported from: `BlockCollision.correctPosition`
    pub(super) fn push_out(&self, x: i32, y: i32, z: i32, player: &mut BoundingBox) {
        const EXPANSION: f64 = COLLISION_TOLERANCE * 2.0;
        player.expand_xyz(EXPANSION, 0.0, EXPANSION);

        for bounding_box in self.boxes.iter() {
            if !bounding_box.check_intersection_i(x, y, z, player) {
                continue;
            }
            let mut block = *bounding_box;
            block.translate(x as f64, y as f64, z as f64);

            let ulp_x = PUSH_AWAY_TOLERANCE.max(ulp(player.middle_x(), player.size_x(), x));
            let ulp_z = PUSH_AWAY_TOLERANCE.max(ulp(player.middle_z(), player.size_z(), z));
            let mut touched = TouchedBox { block, player, block_y: y, ulp_x, ulp_z };
            touched.push(Direction::North, ulp_z);
            touched.push(Direction::South, ulp_z);
            touched.push(Direction::East, ulp_x);
            touched.push(Direction::West, ulp_x);
            touched.push(Direction::Up, PUSH_AWAY_TOLERANCE);
            touched.push(Direction::Down, PUSH_AWAY_TOLERANCE);

            match self.fix {
                Some(CollisionFix::Bell(fix)) => fix.push(touched),
                Some(CollisionFix::Conduit(fix)) => fix.push(touched),
                Some(CollisionFix::Door(fix)) => fix.push(touched),
                Some(CollisionFix::EndPortal(fix)) => fix.push(touched),
                Some(CollisionFix::GlassPane(fix)) => fix.push(touched),
                Some(CollisionFix::Lantern(fix)) => fix.push(touched),
                Some(CollisionFix::SeaPickle(fix)) => fix.push(touched),
                Some(CollisionFix::Trapdoor(fix)) => fix.push(touched),
                Some(CollisionFix::TurtleEgg(fix)) => fix.push(touched),
                Some(CollisionFix::Chest(_) | CollisionFix::Scaffolding(_)) | None => {}
            }
        }

        player.expand_xyz(-EXPANSION, 0.0, -EXPANSION);
    }

    pub fn check_intersection(&self, x: f64, y: f64, z: f64, player: &BoundingBox) -> bool {
        self.boxes.iter().any(|it| it.check_intersection(x, y, z, player))
    }

    pub fn check_intersection_i(&self, x: i32, y: i32, z: i32, player: &BoundingBox) -> bool {
        self.check_intersection(x as f64, y as f64, z as f64, player)
    }

    /// How far a box can go along an axis before it hits this block
    pub fn compute_collision_offset(
        &self,
        x: f64,
        y: f64,
        z: f64,
        moving: &BoundingBox,
        axis: Axis,
        mut offset: f64,
    ) -> f64 {
        for bounding_box in self.boxes.iter() {
            offset = bounding_box.max_offset((x, y, z), moving, axis, offset);
            if offset.abs() < COLLISION_TOLERANCE {
                return 0.0;
            }
        }
        offset
    }

    /// Whether the whole block is below a box
    pub fn is_below(&self, block_y: i32, bounding_box: &BoundingBox) -> bool {
        self.boxes
            .iter()
            .all(|it| block_y as f64 + it.max_y() - bounding_box.min_y() <= COLLISION_TOLERANCE)
    }
}

/// The biggest floating point error a coordinate of the player can have, as the client sends floats
fn ulp(player_middle: f64, player_size: f64, block: i32) -> f64 {
    let value = (player_middle.abs() + player_size / 2.0).max((block.abs() + 1) as f64) as f32;
    (value.next_up() - value) as f64
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::level::block::java_block::JavaBlock;

    /// A state of a block with the given properties and a full block as its box
    pub fn full_block(name: &str, properties: &[(&str, &str)]) -> BlockCollision {
        let state = JavaBlock::by_identifier(name)
            .unwrap()
            .states()
            .find(|state| properties.iter().all(|(key, value)| state.value(key) == Some(value)))
            .unwrap_or_else(|| panic!("{name} has no {properties:?}"));
        let boxes = [BoundingBox::from_min_max(0.0, 0.0, 0.0, 1.0, 1.0, 1.0)];
        BlockCollision::for_state(state, boxes.into(), false).unwrap()
    }

    /// Where a player ends up next to the block at 0, 0, 0
    pub fn push(block: &BlockCollision, min: [f64; 3], max: [f64; 3]) -> BoundingBox {
        let mut player = BoundingBox::from_min_max(min[0], min[1], min[2], max[0], max[1], max[2]);
        block.push_out(0, 0, 0, &mut player);
        player
    }

    /// Equal, except for rounding
    pub fn assert_near(actual: f64, expected: f64) {
        assert!((actual - expected).abs() < 1e-9, "expected {expected}, got {actual}");
    }

    #[test]
    fn a_player_right_next_to_a_block_gets_a_small_gap() {
        let stone = full_block("stone", &[]);
        let player = push(&stone, [1.0, 0.0, 0.2], [1.6, 1.8, 0.8]);
        assert!(player.min_x() > 1.0 && player.min_x() < 1.0001, "{}", player.min_x());
    }

    #[test]
    fn a_player_in_a_block_stays_there() {
        let stone = full_block("stone", &[]);
        let player = push(&stone, [0.2, 0.2, 0.2], [0.8, 2.0, 0.8]);
        assert_eq!(player, BoundingBox::from_min_max(0.2, 0.2, 0.2, 0.8, 2.0, 0.8));
    }

    #[test]
    fn the_error_grows_with_the_distance_to_the_center_of_the_world() {
        assert_eq!(ulp(0.5, 0.6, 0), f32::EPSILON as f64);
        assert_eq!(ulp(-1_000_000.0, 0.6, -1_000_001), 0.0625);
    }

    #[test]
    fn only_blocks_with_boxes_have_a_collision() {
        let state = |name: &str| JavaBlock::by_identifier(name).unwrap().states().next().unwrap();
        assert!(BlockCollision::for_state(state("air"), Vec::new(), false).is_none());
        let shulker_box = BlockCollision::for_state(state("red_shulker_box"), Vec::new(), false).unwrap();
        assert_eq!(shulker_box.bounding_boxes().len(), 1);
    }

    #[test]
    fn a_chest_pushes_teleports_up() {
        assert_eq!(full_block("chest", &[]).push_up_for_teleport(), 0.075);
        assert_eq!(full_block("trapped_chest", &[]).push_up_for_teleport(), 0.0);
        assert_eq!(full_block("ender_chest", &[]).push_up_for_teleport(), 0.0);
    }
}
