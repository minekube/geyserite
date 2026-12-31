use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use super::Tree;

/// A single update and one for many blocks set this for every block that is just replaced
const USUAL_FLAGS: [&str; 2] = ["{Neighbors: (), Network: ()}", "3"];
const AIR: &str = "minecraft:air[]";

/// What happened to the blocks. How many ticks the changes of the server need, and so whether they
/// come one by one or together, is different in each run. A block that moves or opens can also be told
/// more than once. So what counts is how the blocks look at the end, and what else they were.
#[derive(Default)]
pub struct Blocks {
    /// The blocks with water in them
    wet: HashSet<String>,
    /// The last event of each block
    events: HashMap<String, String>,
}

#[derive(Default)]
struct Changes {
    /// Everything a block or its data was, and the last of them
    all: BTreeMap<&'static str, (BTreeSet<String>, Tree)>,
}

impl Changes {
    fn add(&mut self, kind: &'static str, value: Tree) {
        let (all, last) = self.all.entry(kind).or_default();
        all.insert(value.to_string());
        *last = value;
    }

    fn tree(self) -> Tree {
        let mut fields = Vec::new();
        for (kind, (mut all, last)) in self.all {
            // A block that is replaced is sometimes air for a moment
            all.remove(AIR);
            all.remove(&last.to_string());
            fields.push((kind.to_owned(), last));
            if !all.is_empty() {
                fields.push((format!("{kind} before"), Tree::List(all.into_iter().map(Tree::Leaf).collect())));
            }
        }
        Tree::Map(String::new(), fields)
    }
}

impl Blocks {
    /// Takes the packets about blocks out of those of a step and puts what they say at the end.
    pub fn fold(&mut self, packets: &mut Vec<(&'static str, Tree)>) {
        let mut blocks: BTreeMap<String, Changes> = BTreeMap::new();
        packets.retain_mut(|(name, tree)| match *name {
            "UpdateBlock" => {
                let at = position(tree, "block_position_");
                let layer = tree.get("data_layer").map(Tree::to_string).unwrap_or_default();
                let flags = tree.get("flags").map(Tree::to_string).unwrap_or_default();
                self.change(&mut blocks, at, layer == "1", field(tree, "definition_runtime_id"), &flags);
                false
            }
            "UpdateSubChunkBlocks" => {
                for (list, is_water) in [("standard_blocks", false), ("extra_blocks", true)] {
                    let Some(Tree::List(entries)) = tree.get(list) else { continue };
                    for entry in entries {
                        let flags = field(entry, "update_flags").to_string();
                        self.change(
                            &mut blocks,
                            position(entry, "position_"),
                            is_water,
                            field(entry, "runtime_id"),
                            &flags,
                        );
                    }
                }
                false
            }
            "BlockEntityData" => {
                let mut data = field(tree, "data");
                // The positions come out of a hash map
                if let Some(Tree::Leaf(attached)) = data.get_mut("AttachedBlocks") {
                    *attached = sorted_positions(attached);
                }
                let at = tree.get("block_position").map(|it| position(it, "")).unwrap_or_default();
                blocks.entry(at).or_default().add("data", data);
                false
            }
            // Those who look into a chest are counted again from time to time
            "BlockEvent" => {
                let event = Tree::Leaf(format!("{} {}", field(tree, "event_type"), field(tree, "event_data")));
                blocks.entry(position(tree, "")).or_default().add("event", event);
                false
            }
            _ => true,
        });
        if !blocks.is_empty() {
            let mut tree = |(at, mut changes): (String, Changes)| {
                if let Some((all, last)) = changes.all.get_mut("event") {
                    // The one from before this step may be told once more before the next one
                    if let Some(before) = self.events.insert(at.clone(), last.to_string()) {
                        all.remove(&before);
                    }
                }
                (at, changes.tree())
            };
            let blocks = blocks.into_iter().map(&mut tree).collect();
            packets.push(("Blocks", Tree::Map(String::new(), blocks)));
        }
    }

    fn change(&mut self, blocks: &mut BTreeMap<String, Changes>, at: String, is_water: bool, block: Tree, flags: &str) {
        if is_water {
            // Single updates always say that there is no water, the others only if there was some
            let is_wet = block.as_leaf() != Some(AIR);
            let is_news = if is_wet { self.wet.insert(at.clone()) } else { self.wet.remove(&at) };
            if is_news || is_wet {
                blocks.entry(at).or_default().add("water", block);
            }
            return;
        }
        let changes = blocks.entry(at).or_default();
        if !USUAL_FLAGS.contains(&flags) {
            changes.add("flags", Tree::leaf(flags));
        }
        changes.add("block", block);
    }
}

fn field(tree: &Tree, name: &str) -> Tree {
    tree.get(name).cloned().unwrap_or_default()
}

fn position(tree: &Tree, prefix: &str) -> String {
    let at = ["x", "y", "z"].map(|axis| field(tree, &format!("{prefix}{axis}")).to_string());
    format!("[{}]", at.join(" "))
}

fn sorted_positions(list: &str) -> String {
    let numbers = list.trim_start_matches('[').split(']').next().unwrap_or_default();
    let numbers: Vec<&str> = numbers.split(", ").collect();
    let mut positions: Vec<String> = numbers.chunks(3).map(|position| position.join(" ")).collect();
    positions.sort_unstable();
    positions.join(", ")
}

#[cfg(test)]
mod tests {
    use bedrock_protocol_rs::packet::{
        BlockEventPacket, SubChunkBlockChangeEntry, UpdateBlockPacket, UpdateSubChunkBlocksPacket,
    };

    use super::*;

    fn update(x: i32, layer: u32, block: u32) -> (&'static str, Tree) {
        let packet = UpdateBlockPacket { data_layer: layer, ..UpdateBlockPacket::with_flag_all(x, 1, 2, block) };
        let mut tree = Tree::of(&packet);
        name(&mut tree, "definition_runtime_id");
        ("UpdateBlock", tree)
    }

    fn many(blocks: &[(i32, u32)]) -> (&'static str, Tree) {
        let entry = |(x, runtime_id): &(i32, u32)| SubChunkBlockChangeEntry {
            position_x: *x,
            position_y: 1,
            position_z: 2,
            runtime_id: *runtime_id,
            update_flags: 3,
            message_entity_id: -1,
            message_type: Default::default(),
        };
        let mut tree = Tree::of(&UpdateSubChunkBlocksPacket {
            position_x: 0,
            position_y: 0,
            position_z: 0,
            standard_blocks: blocks.iter().map(entry).collect(),
            extra_blocks: Vec::new(),
        });
        if let Some(Tree::List(entries)) = tree.get_mut("standard_blocks") {
            entries.iter_mut().for_each(|entry| name(entry, "runtime_id"));
        }
        ("UpdateSubChunkBlocks", tree)
    }

    fn name(tree: &mut Tree, field: &str) {
        let Some(Tree::Leaf(id)) = tree.get_mut(field) else { panic!("no {field}") };
        *id = if id == "0" { AIR.to_owned() } else { format!("block {id}") };
    }

    fn fold(mut packets: Vec<(&'static str, Tree)>) -> Vec<(&'static str, Tree)> {
        Blocks::default().fold(&mut packets);
        packets
    }

    #[test]
    fn blocks_can_change_one_by_one_or_together() {
        let single = fold(vec![update(1, 0, 5), update(1, 1, 0), update(2, 0, 6), update(2, 1, 0)]);
        assert_eq!(single, fold(vec![many(&[(1, 5), (2, 6)])]));
        // A moment without a block is not worth a word, but another block is
        assert_eq!(single, fold(vec![update(1, 0, 0), many(&[(1, 5), (2, 6)])]));
        assert_ne!(single, fold(vec![update(1, 0, 7), many(&[(1, 5), (2, 6)])]));
        assert_ne!(single, fold(vec![many(&[(1, 5), (2, 0)])]));
    }

    #[test]
    fn water_that_goes_away_counts() {
        let mut blocks = Blocks::default();
        let mut wet = vec![update(1, 0, 5), update(1, 1, 9)];
        blocks.fold(&mut wet);
        let mut dry = vec![update(1, 0, 5), update(1, 1, 0)];
        blocks.fold(&mut dry);
        assert_eq!(dry[0].1.to_string(), "{[1 1 2]: {block: block 5, water: minecraft:air[]}}");
        assert_ne!(dry, fold(vec![update(1, 0, 5), update(1, 1, 0)]));
    }

    #[test]
    fn an_event_that_is_repeated_is_one() {
        let event = |data| {
            let packet = BlockEventPacket { x: 1, y: 2, z: 3, event_type: 1, event_data: data };
            ("BlockEvent", Tree::of(&packet))
        };
        assert_eq!(fold(vec![event(1), event(1)]), fold(vec![event(1)]));
        assert_ne!(fold(vec![event(1), event(0)]), fold(vec![event(0)]));

        let closes = |packets: Vec<(&'static str, Tree)>| {
            let mut blocks = Blocks::default();
            blocks.fold(&mut vec![event(1)]);
            let mut packets = packets;
            blocks.fold(&mut packets);
            packets
        };
        assert_eq!(closes(vec![event(1), event(0)]), closes(vec![event(0)]));
        assert_ne!(closes(vec![event(2), event(0)]), closes(vec![event(0)]));
        assert_ne!(closes(vec![event(1)]), closes(vec![]));
    }

    #[test]
    fn the_order_of_the_blocks_of_a_piston_does_not_count() {
        assert_eq!(sorted_positions("[5, 1, 2, 4, 1, 2] intarray"), sorted_positions("[4, 1, 2, 5, 1, 2] intarray"));
        assert_ne!(sorted_positions("[5, 1, 2] intarray"), sorted_positions("[5, 2, 1] intarray"));
    }
}
