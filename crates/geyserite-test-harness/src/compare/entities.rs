use std::collections::BTreeMap;

use bedrock_protocol_rs::packet::MoveEntityDeltaFlag;

use super::Tree;
use crate::client::EYES;

/// The fields of an entity
type Fields = BTreeMap<String, Tree>;

/// What a client knows about every entity, score and waypoint. How many packets say it, and when, depends on the threads
/// and ticks of the proxy, so only the result can be compared.
#[derive(Default, Clone)]
pub struct Entities(BTreeMap<String, Fields>, Scores, BTreeMap<String, Fields>);

/// Who has a score and which one, by the ids of the objective and the score
type Scores = BTreeMap<(String, String), (String, Tree)>;

impl Entities {
    /// Takes the state of an entity or a score out of a packet. Returns whether there is something else in it.
    pub fn take(&mut self, packet: &str, tree: &mut Tree) -> bool {
        if packet == "ChangeDimension" {
            self.0.retain(|entity, _| entity == "<the player>");
            return true;
        }
        if packet == "SetScore" {
            self.take_scores(tree);
            return false;
        }
        if packet == "LocatorBar" {
            self.take_waypoints(tree);
            return false;
        }
        if packet == "RemoveObjective" {
            let objective = tree.get("objective_id").and_then(Tree::as_leaf);
            self.1.retain(|(of, _), _| Some(&**of) != objective);
            return true;
        }
        let id = tree.get("runtime_entity_id").or_else(|| tree.get("unique_entity_id")).and_then(Tree::as_leaf);
        let Some(id) = id.map(str::to_owned) else {
            return true;
        };
        if packet == "RemoveEntity" {
            self.0.remove(&id);
            return true;
        }
        let is_own = id == "<the player>";
        let is_known = id.starts_with('<') && !id.starts_with("<unknown");
        let mut nobody = Fields::new();
        // The server throws them in a random direction
        let is_item = id.starts_with("<item ");
        // Whatever is said about somebody who is gone means nothing to a client
        let is_there = is_known && (packet.starts_with("Add") || is_own || self.0.contains_key(&id));
        let fields = if is_there { self.0.entry(id).or_default() } else { &mut nobody };
        let is_more = match packet {
            "AddEntity" | "AddPlayer" | "AddItemEntity" | "AddPainting" => {
                fields.clear();
                // So a move to where it already is changes nothing. The server repeats the place now and then.
                add_place(fields, tree.get("position"), &["x", "y", "z"]);
                add_place(fields, tree.get("rotation"), &["pitch", "yaw", "head_yaw"]);
                add_place(fields, tree.get("head_rotation"), &["head_yaw"]);
                add_metadata(fields, tree);
                add_attributes(fields, tree);
                true
            }
            "SetEntityData" => {
                add_metadata(fields, tree);
                false
            }
            "UpdateAttributes" => {
                add_attributes(fields, tree);
                false
            }
            "SetEntityMotion" => {
                fields.extend(tree.get("motion").map(|motion| ("motion".to_owned(), rounded(motion))));
                false
            }
            "MoveEntityAbsolute" => {
                add_place(fields, tree.get("position"), &["x", "y", "z"]);
                add_place(fields, tree.get("rotation"), &["pitch", "yaw", "head_yaw"]);
                false
            }
            // For other players
            "MovePlayer" if !is_own && tree.get("mode").and_then(Tree::as_leaf) == Some("Normal") => {
                add_place(fields, tree.get("position"), &["x", "y", "z"]);
                add_place(fields, tree.get("rotation"), &["pitch", "yaw", "head_yaw"]);
                // This packet has the place of the eyes
                let eyes = fields.get("y").and_then(Tree::as_leaf).and_then(|y| y.parse::<f32>().ok());
                fields.extend(eyes.map(|y| ("y".to_owned(), rounded(&Tree::leaf(y - EYES)))));
                false
            }
            "MoveEntityDelta" => {
                use MoveEntityDeltaFlag as Flag;
                let flags: u16 =
                    tree.get("flags").and_then(Tree::as_leaf).and_then(|it| it.parse().ok()).unwrap_or_default();
                let place = |fields: &Fields| ["x", "y", "z"].map(|name| fields.get(name).cloned());
                let before = place(fields);
                let names = [
                    (Flag::HasX, "x"),
                    (Flag::HasY, "y"),
                    (Flag::HasZ, "z"),
                    (Flag::HasPitch, "pitch"),
                    (Flag::HasYaw, "yaw"),
                    (Flag::HasHeadYaw, "head_yaw"),
                ];
                for (_, name) in names.into_iter().filter(|(flag, _)| flags & flag.bit() != 0) {
                    fields.extend(tree.get(name).map(|value| (name.to_owned(), rounded(value))));
                }
                // Whether it moves smoothly to its new place, which only this packet decides
                if place(fields) != before {
                    let snaps = flags & Flag::Teleporting.bit() != 0
                        || tree.get("force_move").and_then(Tree::as_leaf) == Some("true");
                    fields.insert((if snaps { "snaps" } else { "glides" }).to_owned(), Tree::leaf(true));
                }
                false
            }
            _ => true,
        };
        if is_item {
            fields.retain(|name, _| !matches!(&**name, "x" | "y" | "z" | "yaw" | "motion"));
        }
        is_more
    }

    /// The proxy decides by the time how many scores one packet has
    fn take_scores(&mut self, tree: &Tree) {
        let leaf = |tree: &Tree, field: &str| tree.get(field).and_then(Tree::as_leaf).unwrap_or_default().to_owned();
        let removes = leaf(tree, "action") == "Remove";
        let Some(Tree::List(infos)) = tree.get("infos") else { return };
        for info in infos {
            let id = (leaf(info, "objective_id"), leaf(info, "scoreboard_id"));
            // The newest versions have both kinds in one packet, and those to remove have no type
            if removes || leaf(info, "scorer_type") == "Invalid" {
                self.1.remove(&id);
            } else {
                let who = format!("{} {}{}", leaf(info, "scorer_type"), leaf(info, "entity_id"), leaf(info, "name"));
                self.1.insert(id, (who, info.get("score").cloned().unwrap_or(Tree::leaf(0))));
            }
        }
    }

    /// There is a packet for each step that anybody takes
    fn take_waypoints(&mut self, tree: &mut Tree) {
        let Some(Tree::List(payloads)) = tree.get_mut("waypoints") else { return };
        for payload in payloads {
            let handle = payload.get("group_handle").map(Tree::to_string).unwrap_or_default();
            if payload.get("action_flag").and_then(Tree::as_leaf) == Some("Remove") {
                self.2.remove(&handle);
            } else if let Some(Tree::Map(_, fields)) = payload.get_mut("waypoint") {
                let fields = std::mem::take(fields).into_iter().filter(|(name, _)| name != "update_flag");
                self.2.entry(handle).or_default().extend(fields);
            }
        }
    }

    pub fn tree(&self) -> Tree {
        let named = |name: String, fields: &Fields| {
            (name, Tree::Map(String::new(), fields.iter().map(|(name, value)| (name.clone(), value.clone())).collect()))
        };
        let entities = self.0.iter().map(|(id, fields)| named(format!("[{id}]"), fields));
        let waypoints = self.2.iter().map(|(handle, fields)| named(format!("[waypoint {handle}]"), fields));
        let mut scores = BTreeMap::<_, Vec<_>>::new();
        for ((objective, _), score) in &self.1 {
            scores.entry(format!("[scores of {objective}]")).or_default().push(score.clone());
        }
        let scores = scores.into_iter().map(|(objective, mut scores)| {
            scores.sort_by(|(one, _), (other, _)| one.cmp(other));
            (objective, Tree::Map(String::new(), scores))
        });
        Tree::Map(String::new(), entities.chain(waypoints).chain(scores).collect())
    }
}

fn add_place(fields: &mut Fields, place: Option<&Tree>, names: &[&str]) {
    let values: Vec<_> = match place {
        Some(Tree::Map(_, values)) => values.iter().map(|(_, value)| value).collect(),
        Some(Tree::List(values)) => values.iter().collect(),
        Some(value) => vec![value],
        None => return,
    };
    fields.extend(names.iter().zip(values).map(|(name, value)| ((*name).to_owned(), rounded(value))));
}

fn add_metadata(fields: &mut Fields, tree: &mut Tree) {
    let metadata = tree.get_mut("metadata").map(std::mem::take);
    if let Some(Tree::Map(_, parts)) = metadata {
        for (part, values) in parts {
            match values {
                Tree::Map(_, values) if part == "entries" => fields.extend(values),
                Tree::Map(_, flags) if part == "flags" => {
                    for (flag, is_on) in flags {
                        let field = format!("flag {flag}");
                        if is_on.as_leaf() == Some("true") {
                            fields.insert(field, is_on);
                        } else {
                            // The same as one that was never sent
                            fields.remove(&field);
                        }
                    }
                }
                _ => {}
            }
        }
    }
    let Some(Tree::Map(_, kinds)) = tree.get_mut("properties").map(std::mem::take) else {
        return;
    };
    for (kind, values) in kinds {
        let Tree::List(values) = values else { continue };
        for value in values {
            let index = value.get("index").map(Tree::to_string).unwrap_or_default();
            fields.insert(format!("{kind} {index}"), value);
        }
    }
}

fn add_attributes(fields: &mut Fields, tree: &mut Tree) {
    let Some(Tree::List(attributes)) = tree.get_mut("attributes").map(std::mem::take) else {
        return;
    };
    for attribute in attributes {
        let name = attribute.get("name").map(Tree::to_string).unwrap_or_default();
        // The packet that adds an entity only has some of the fields
        let known = ["minimum", "maximum", "value"]
            .into_iter()
            .filter_map(|field| Some((field.to_owned(), attribute.get(field)?.clone())));
        fields.insert(format!("attribute {name}"), Tree::Map(String::new(), known.collect()));
    }
}

/// Without what only the way of the calculation changes
pub(super) fn rounded(tree: &Tree) -> Tree {
    match tree {
        Tree::Leaf(value) => Tree::Leaf(
            value.parse::<f32>().map_or(value.clone(), |value| format!("{:.2}", (value * 100.0).round() / 100.0 + 0.0)),
        ),
        Tree::List(values) => Tree::List(values.iter().map(rounded).collect()),
        Tree::Map(name, fields) => {
            Tree::Map(name.clone(), fields.iter().map(|(name, value)| (name.clone(), rounded(value))).collect())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(fields: &[(&str, Tree)]) -> Tree {
        Tree::Map(String::new(), fields.iter().map(|(name, value)| ((*name).to_owned(), value.clone())).collect())
    }

    fn add(metadata: Tree) -> Tree {
        map(&[("runtime_entity_id", Tree::leaf("<pig>")), ("metadata", metadata)])
    }

    #[test]
    fn it_does_not_matter_how_many_scores_a_packet_has() {
        let score = |id: i32, kind: &str, score: i32| {
            let name = ("name", Tree::leaf(format!("line{id}")));
            let id = ("scoreboard_id", Tree::leaf(id));
            map(&[
                id,
                ("objective_id", Tree::leaf(1)),
                ("scorer_type", Tree::leaf(kind)),
                ("score", Tree::leaf(score)),
                name,
            ])
        };
        let packet = |infos: &[Tree]| map(&[("action", Tree::leaf("Set")), ("infos", Tree::List(infos.to_vec()))]);
        let (mut one, mut many) = (Entities::default(), Entities::default());
        one.take("SetScore", &mut packet(&[score(1, "Fake", 5), score(2, "Fake", 7)]));
        for info in [score(2, "Fake", 7), score(3, "Fake", 1), score(1, "Fake", 5), score(3, "Invalid", 0)] {
            assert!(!many.take("SetScore", &mut packet(&[info])));
        }
        assert_eq!(one.tree(), many.tree());
        assert_eq!(one.tree().get("[scores of 1]").and_then(|scores| scores.get("Fake line2")), Some(&Tree::leaf(7)));

        assert!(one.take("RemoveObjective", &mut map(&[("objective_id", Tree::leaf(1))])));
        assert_eq!(one.tree(), Tree::Map(String::new(), Vec::new()));
    }

    #[test]
    fn a_waypoint_is_where_it_was_last() {
        let packet = |action: &str, x: i32| {
            let waypoint = map(&[("update_flag", Tree::leaf(x)), ("x", Tree::leaf(x))]);
            let payload =
                [("group_handle", Tree::leaf("Alex")), ("waypoint", waypoint), ("action_flag", Tree::leaf(action))];
            map(&[("waypoints", Tree::List(vec![map(&payload)]))])
        };
        let mut waypoints = Entities::default();
        for x in [1, 2] {
            assert!(!waypoints.take("LocatorBar", &mut packet("Update", x)));
        }
        assert_eq!(waypoints.tree(), map(&[("[waypoint Alex]", map(&[("x", Tree::leaf(2))]))]));
        waypoints.take("LocatorBar", &mut packet("Remove", 3));
        assert_eq!(waypoints.tree(), map(&[]));
    }

    #[test]
    fn many_packets_say_the_same_as_one() {
        let flags = || map(&[("Silent", Tree::leaf(true))]);
        let mut one = Entities::default();
        let all = map(&[("entries", map(&[("NAME", Tree::leaf("a")), ("SCALE", Tree::leaf(1))])), ("flags", flags())]);
        assert!(one.take("AddEntity", &mut add(all)));

        let mut many = Entities::default();
        assert!(many
            .take("AddEntity", &mut add(map(&[("entries", map(&[("NAME", Tree::leaf("b"))])), ("flags", map(&[]))]))));
        for metadata in [
            map(&[("entries", map(&[("NAME", Tree::leaf("a"))])), ("flags", flags())]),
            map(&[("entries", map(&[("SCALE", Tree::leaf(1))])), ("flags", map(&[]))]),
        ] {
            assert!(!many.take("SetEntityData", &mut add(metadata)));
        }
        assert_eq!(one.tree(), many.tree());

        let id = ("runtime_entity_id", Tree::leaf("<pig>"));
        let x_only = Tree::leaf(MoveEntityDeltaFlag::HasX.bit());
        many.take(
            "MoveEntityDelta",
            &mut map(&[id.clone(), ("flags", x_only), ("x", Tree::leaf(1.501)), ("y", Tree::leaf(9))]),
        );
        let pig = many.tree().get("[<pig>]").cloned().unwrap();
        assert_eq!((pig.get("x"), pig.get("y")), (Some(&Tree::leaf("1.50")), None));
        many.take("RemoveEntity", &mut map(&[id]));
        assert_eq!(many.tree(), Entities::default().tree());
    }

    #[test]
    fn a_move_to_the_same_place_changes_nothing() {
        let id = ("runtime_entity_id", Tree::leaf("<Alex>"));
        let vector = |x, y, z| map(&[("x", Tree::leaf(x)), ("y", Tree::leaf(y)), ("z", Tree::leaf(z))]);
        let mut entities = Entities::default();
        entities.take(
            "AddPlayer",
            &mut map(&[id.clone(), ("position", vector(1.5, -60.0, 2.5)), ("rotation", vector(0.0, 90.0, 45.0))]),
        );
        let before = entities.tree();
        let mut walk = |x, mode: &str| {
            let place = [("position", vector(x, -58.38, 2.5)), ("rotation", vector(0.0, 90.0, 45.0))];
            let is_more = entities
                .take("MovePlayer", &mut map(&[&[id.clone(), ("mode", Tree::leaf(mode))], &place[..]].concat()));
            (is_more, entities.tree() == before)
        };
        assert_eq!(walk(1.5, "Normal"), (false, true));
        assert_eq!(walk(2.5, "Normal"), (false, false));
        assert!(walk(1.5, "Teleport").0);
    }
}
