//! The boxes of the vanilla blocks: what players collide with and what they can click
//!
//! Ported from: org/geysermc/geyser/registry/loader/BlockShapeRegistryLoader.java
//! Ported from: org/geysermc/geyser/registry/loader/CollisionRegistryLoader.java

use std::sync::LazyLock;

use crate::level::block::BlockState;
use crate::level::physics::BoundingBox;
use crate::tables::{Numbers, Parts};
use crate::translator::collision::BlockCollision;

/// The collisions and then the outlines. Each of them has the different lists of boxes, and for every
/// block state the number of its list.
static TABLE: Parts = Parts::new(include_bytes!("../../../tables/block_boxes.bin"));

const COLLISIONS: usize = 0;
const OUTLINES: usize = 1;

/// Instead of a list, if players can walk through the block
const NO_COLLISION: usize = 0xffff;
/// Added to the number of a list, which is multiplied with 4 for that
const DIFFERS_IN_BEDROCK: usize = 2;
const IS_SOLID: usize = 1;

fn boxes(list: &[u8]) -> Box<[BoundingBox]> {
    let mut numbers = list.chunks_exact(8).map(|it| f64::from_le_bytes(it.try_into().expect("8 bytes")));
    let mut next = || numbers.next().expect("a box has 6 numbers");
    (0..list.len() / 48).map(|_| BoundingBox::new(next(), next(), next(), next(), next(), next())).collect()
}

/// The collision of a block state of vanilla, `None` if a player can walk through it
pub fn collision(java_id: i32) -> Option<BlockCollision> {
    // Few and small, and needed on every tick
    static LISTS: LazyLock<Box<[Box<[BoundingBox]>]>> =
        LazyLock::new(|| TABLE.parts(COLLISIONS).parts(0).iter().map(boxes).collect());

    let states: Numbers<2> = TABLE.parts(COLLISIONS).numbers(1);
    let collision = states.get(usize::try_from(java_id).ok()?).filter(|it| *it != NO_COLLISION)?;
    let differs = collision & DIFFERS_IN_BEDROCK != 0;
    let state = differs.then(|| BlockState::from_java_id(java_id));
    Some(BlockCollision::of_vanilla(&LISTS[collision / 4], state, collision & IS_SOLID != 0))
}

/// The outline of a block state of vanilla, which is what the player can click. For many blocks it is
/// different from the collision. Only custom blocks need it, so it isn't kept.
///
/// Ported from: `BlockRegistries.SHAPES`
pub fn outline(java_id: i32) -> Box<[BoundingBox]> {
    let states: Numbers<2> = TABLE.parts(OUTLINES).numbers(1);
    let list = usize::try_from(java_id).ok().and_then(|java_id| states.get(java_id));
    list.map_or_else(Default::default, |list| boxes(TABLE.parts(OUTLINES).parts(0).at(list)))
}

#[cfg(test)]
mod tests {
    use valence_nbt::{Compound, List, Value};

    use super::*;
    use crate::level::block::java_block::state;
    use crate::level::block::JavaBlock;
    use crate::registry::populator::network_nbt::read_gzip_nbt;
    use crate::tables::making::{self, Distinct};

    /// The boxes every block state has in a file of the mappings, and at which place in it they are
    fn load(name: &str) -> Vec<(i32, Vec<BoundingBox>)> {
        let file: Compound = read_gzip_nbt(&format!("resources/mappings/{name}")).unwrap();
        let Some(Value::IntArray(indices)) = file.get("indices") else { panic!("{name} has no indices") };
        let Some(Value::List(List::List(shapes))) = file.get("shapes") else { panic!("{name} has no shapes") };
        let parse = |values: &List| {
            let List::Double(values) = values else { panic!("{name} has {values:?} as a box") };
            let [x, y, z, width, height, depth] = values[..] else { panic!("{name} has {values:?} as a box") };
            BoundingBox::new(x, y, z, width, height, depth)
        };
        let boxes = |index: &i32| {
            let mut boxes: Vec<_> = match &shapes[*index as usize] {
                List::List(boxes) => boxes.iter().map(parse).collect(),
                // Blocks without a box have a list without a type
                List::End => Vec::new(),
                other => panic!("{name} has {other:?} as boxes"),
            };
            // Java sorts by the lowest middle Y to keep correction deterministic
            boxes.sort_by(|left, right| left.middle_y().total_cmp(&right.middle_y()));
            (*index, boxes)
        };
        let states: Vec<_> = indices.iter().map(boxes).collect();
        assert_eq!(states.len(), JavaBlock::vanilla_states(), "{name}");
        states
    }

    /// Ported from: `CollisionRegistryLoader.load`
    fn load_collisions() -> Vec<Option<BlockCollision>> {
        let states = (0..).zip(load("collisions.nbt"));
        // The mappings put the full block at the second place
        let collision = |(java_id, (index, boxes)): (i32, (i32, Vec<BoundingBox>))| {
            BlockCollision::for_state(BlockState::from_java_id(java_id), boxes, index == 1)
        };
        states.map(collision).collect()
    }

    fn bytes(boxes: &[BoundingBox]) -> Vec<u8> {
        let numbers = |it: &BoundingBox| {
            [it.middle_x(), it.middle_y(), it.middle_z(), it.size_x(), it.size_y(), it.size_z()]
        };
        boxes.iter().flat_map(numbers).flat_map(f64::to_le_bytes).collect()
    }

    #[test]
    fn block_boxes_table_fits() {
        let mut lists = Distinct::default();
        let collisions = load_collisions().into_iter().map(|collision| {
            let Some(collision) = collision else { return NO_COLLISION };
            let differs = if collision.differs_in_bedrock() { DIFFERS_IN_BEDROCK } else { 0 };
            let list = lists.number_of(bytes(collision.bounding_boxes()));
            list * 4 + differs + usize::from(collision.is_solid())
        });
        let collisions = making::numbers::<2>(collisions.collect::<Vec<_>>());
        let collisions = making::parts([making::parts(lists.parts), collisions]);

        let mut lists = Distinct::default();
        let outlines: Vec<_> =
            load("block_shapes.nbt").iter().map(|(_, boxes)| lists.number_of(bytes(boxes))).collect();
        let outlines = making::parts([making::parts(lists.parts), making::numbers::<2>(outlines)]);
        making::check(
            "block_boxes.bin",
            include_bytes!("../../../tables/block_boxes.bin"),
            &making::parts([collisions, outlines]),
        );
    }

    #[test]
    fn every_block_state_has_the_boxes_of_the_mappings() {
        let same = |left: &Option<BlockCollision>, right: &Option<BlockCollision>| {
            format!("{left:?}") == format!("{right:?}")
        };
        for (java_id, expected) in (0..).zip(load_collisions()) {
            assert!(same(&collision(java_id), &expected), "{}", BlockState::from_java_id(java_id));
        }
        for (java_id, (_, expected)) in (0..).zip(load("block_shapes.nbt")) {
            assert_eq!(*outline(java_id), *expected, "{}", BlockState::from_java_id(java_id));
        }
        for unknown in [-1, JavaBlock::vanilla_states() as i32, i32::MAX] {
            assert!(collision(unknown).is_none() && outline(unknown).is_empty());
        }
    }

    #[test]
    fn what_can_be_clicked_differs_from_what_stops_players() {
        let id = |block| state(block, &[]).java_id();
        assert!(!outline(id("short_grass")).is_empty() && outline(id("air")).is_empty());
        assert!(collision(id("short_grass")).is_none());
        let is_solid = |block| collision(id(block)).unwrap().is_solid();
        assert!(is_solid("stone") && !is_solid("oak_slab"));
        // Chests are taller in Bedrock
        let push_up = |block| collision(id(block)).unwrap().push_up_for_teleport();
        assert_eq!((push_up("chest"), push_up("trapped_chest")), (0.075, 0.0));
    }
}
