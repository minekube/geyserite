use std::collections::BTreeMap;

use bedrock_protocol_rs::packet::MoveEntityDeltaFlag;

use super::Tree;

/// The fields of an entity
type Fields = BTreeMap<String, Tree>;

/// What a client knows about every entity. How many packets say it, and when, depends on the threads
/// and ticks of the proxy, so only the result can be compared.
#[derive(Default, Clone)]
pub struct Entities(BTreeMap<String, Fields>);

impl Entities {
    /// Takes the state of an entity out of a packet. Returns whether there is something else in it.
    pub fn take(&mut self, packet: &str, tree: &mut Tree) -> bool {
        if packet == "ChangeDimension" {
            self.0.retain(|entity, _| entity == "<the player>");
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
        let is_known = id.starts_with('<') && !id.starts_with("<unknown");
        let mut nobody = Fields::new();
        let fields = if is_known { self.0.entry(id).or_default() } else { &mut nobody };
        match packet {
            "AddEntity" | "AddPlayer" | "AddItemEntity" | "AddPainting" => {
                fields.clear();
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
                for (field, names) in [("position", ["x", "y", "z"]), ("rotation", ["pitch", "yaw", "head_yaw"])] {
                    let Some(Tree::Map(_, values)) = tree.get(field) else { continue };
                    fields.extend(names.into_iter().zip(values).map(|(name, (_, value))| (name.to_owned(), rounded(value))));
                }
                false
            }
            "MoveEntityDelta" => {
                use MoveEntityDeltaFlag as Flag;
                let flags: u16 = tree.get("flags").and_then(Tree::as_leaf).and_then(|it| it.parse().ok()).unwrap_or_default();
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
                false
            }
            _ => true,
        }
    }

    pub fn tree(&self) -> Tree {
        let entity = |(id, fields): (&String, &Fields)| {
            (format!("[{id}]"), Tree::Map(String::new(), fields.iter().map(|(name, value)| (name.clone(), value.clone())).collect()))
        };
        Tree::Map(String::new(), self.0.iter().map(entity).collect())
    }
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
        let known = ["minimum", "maximum", "value"].into_iter().filter_map(|field| Some((field.to_owned(), attribute.get(field)?.clone())));
        fields.insert(format!("attribute {name}"), Tree::Map(String::new(), known.collect()));
    }
}

/// Without what only the way of the calculation changes
fn rounded(tree: &Tree) -> Tree {
    match tree {
        Tree::Leaf(value) => Tree::Leaf(value.parse::<f32>().map_or(value.clone(), |value| format!("{:.2}", value + 0.0))),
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
    fn many_packets_say_the_same_as_one() {
        let flags = || map(&[("Silent", Tree::leaf(true))]);
        let mut one = Entities::default();
        let all = map(&[("entries", map(&[("NAME", Tree::leaf("a")), ("SCALE", Tree::leaf(1))])), ("flags", flags())]);
        assert!(one.take("AddEntity", &mut add(all)));

        let mut many = Entities::default();
        assert!(many.take("AddEntity", &mut add(map(&[("entries", map(&[("NAME", Tree::leaf("b"))])), ("flags", map(&[]))]))));
        for metadata in [
            map(&[("entries", map(&[("NAME", Tree::leaf("a"))])), ("flags", flags())]),
            map(&[("entries", map(&[("SCALE", Tree::leaf(1))])), ("flags", map(&[]))]),
        ] {
            assert!(!many.take("SetEntityData", &mut add(metadata)));
        }
        assert_eq!(one.tree(), many.tree());

        let id = ("runtime_entity_id", Tree::leaf("<pig>"));
        let x_only = Tree::leaf(MoveEntityDeltaFlag::HasX.bit());
        many.take("MoveEntityDelta", &mut map(&[id.clone(), ("flags", x_only), ("x", Tree::leaf(1.501)), ("y", Tree::leaf(9))]));
        let pig = many.tree().get("[<pig>]").cloned().unwrap();
        assert_eq!((pig.get("x"), pig.get("y")), (Some(&Tree::leaf("1.50")), None));
        many.take("RemoveEntity", &mut map(&[id]));
        assert_eq!(many.tree(), Entities::default().tree());
    }
}
