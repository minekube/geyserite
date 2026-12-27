use std::collections::{BTreeSet, HashMap, VecDeque};

use super::Tree;

/// What names an element of a list. Elements with the same name are compared with each other.
const NAMES: [&str; 16] = [
    "identifier",
    "name",
    "uuid",
    "recipe_id",
    "net_id",
    "id",
    "runtime_entity_id",
    "unique_entity_id",
    "container_id",
    "slot",
    "block_position",
    "position",
    "text_type",
    "sound",
    "event_type",
    "command",
];
/// Longer lists are not searched for the longest common part, which takes the product of the lengths
const SEARCHABLE: usize = 4_000_000;

/// One field that is not the same
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Difference {
    pub path: String,
    /// What the Java Geyser sent, or nothing if it did not send the field
    pub java: Option<String>,
    pub rust: Option<String>,
}

/// Finds the fields that differ. `path` is where the trees come from.
pub fn diff(path: &str, java: &Tree, rust: &Tree) -> Vec<Difference> {
    let mut differences = Vec::new();
    compare(path, java, rust, &mut differences);
    differences
}

fn compare(path: &str, java: &Tree, rust: &Tree, differences: &mut Vec<Difference>) {
    if java == rust {
        return;
    }
    match (java, rust) {
        (Tree::Map(java_name, java_fields), Tree::Map(rust_name, rust_fields)) if java_name == rust_name => {
            let names: BTreeSet<&String> = java_fields.iter().chain(rust_fields).map(|(name, _)| name).collect();
            for name in names {
                let path = format!("{path}.{name}");
                match (java.get(name), rust.get(name)) {
                    (Some(java), Some(rust)) => compare(&path, java, rust, differences),
                    (java, rust) => push(path, java, rust, differences),
                }
            }
        }
        (Tree::List(java), Tree::List(rust)) => compare_lists(path, java, rust, differences),
        _ => push(path.to_owned(), Some(java), Some(rust), differences),
    }
}

fn push(path: String, java: Option<&Tree>, rust: Option<&Tree>, differences: &mut Vec<Difference>) {
    differences.push(Difference { path, java: java.map(Tree::to_string), rust: rust.map(Tree::to_string) });
}

fn compare_lists(path: &str, java: &[Tree], rust: &[Tree], differences: &mut Vec<Difference>) {
    let (mut java_left, mut rust_left) = without_common(java, rust);
    // The same elements at other places are one difference and not one for each of them
    let mut places: HashMap<u64, VecDeque<usize>> = HashMap::new();
    rust_left.iter().for_each(|index| places.entry(rust[*index].hash()).or_default().push_back(*index));
    let mut moved = Vec::new();
    java_left.retain(|index| {
        let place = places.get_mut(&java[*index].hash()).and_then(VecDeque::pop_front);
        moved.extend(place.map(|place| (*index, place)));
        place.is_none()
    });
    rust_left.retain(|index| !moved.iter().any(|(_, place)| place == index));
    if let Some((from, to)) = moved.first() {
        differences.push(Difference {
            path: format!("{path} order of {} elements", moved.len()),
            java: Some(format!("{from}: {}", java[*from])),
            rust: Some(format!("{to}: the same")),
        });
    }

    let mut named: HashMap<String, VecDeque<usize>> = HashMap::new();
    for index in &rust_left {
        named.entry(name_of(&rust[*index]).unwrap_or_default()).or_default().push_back(*index);
    }
    let mut paired = Vec::new();
    for index in java_left {
        let name = name_of(&java[index]).unwrap_or_default();
        let place = if name.is_empty() { index.to_string() } else { name.clone() };
        let path = format!("{path}[{place}]");
        match named.get_mut(&name).and_then(VecDeque::pop_front) {
            Some(partner) => {
                paired.push(partner);
                compare(&path, &java[index], &rust[partner], differences);
            }
            None => push(path, Some(&java[index]), None, differences),
        }
    }
    for index in rust_left.into_iter().filter(|index| !paired.contains(index)) {
        let place = name_of(&rust[index]).unwrap_or_else(|| index.to_string());
        push(format!("{path}[{place}]"), None, Some(&rust[index]), differences);
    }
}

fn name_of(element: &Tree) -> Option<String> {
    let names: Vec<String> = NAMES
        .iter()
        .filter_map(|name| element.get(name))
        .map(Tree::to_string)
        .filter(|name| !matches!(&**name, "" | "\"\"" | "None"))
        .collect();
    (!names.is_empty()).then(|| names.join(" "))
}

/// The places of the elements that are not part of the longest common sequence
fn without_common(java: &[Tree], rust: &[Tree]) -> (Vec<usize>, Vec<usize>) {
    let java: Vec<u64> = java.iter().map(Tree::hash).collect();
    let rust: Vec<u64> = rust.iter().map(Tree::hash).collect();
    let start = java.iter().zip(&rust).take_while(|(java, rust)| java == rust).count();
    let same_end = java[start..].iter().rev().zip(rust[start..].iter().rev()).take_while(|(java, rust)| java == rust);
    let end = same_end.count();
    let (java_part, rust_part) = (&java[start..java.len() - end], &rust[start..rust.len() - end]);
    if java_part.len() * rust_part.len() > SEARCHABLE {
        return ((start..start + java_part.len()).collect(), (start..start + rust_part.len()).collect());
    }

    // lengths[i][j] is the length of the longest common sequence of what follows i and j
    let width = rust_part.len() + 1;
    let mut lengths = vec![0u32; (java_part.len() + 1) * width];
    for i in (0..java_part.len()).rev() {
        for j in (0..rust_part.len()).rev() {
            lengths[i * width + j] = if java_part[i] == rust_part[j] {
                lengths[(i + 1) * width + j + 1] + 1
            } else {
                lengths[(i + 1) * width + j].max(lengths[i * width + j + 1])
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    let (mut java_left, mut rust_left) = (Vec::new(), Vec::new());
    while i < java_part.len() && j < rust_part.len() {
        if java_part[i] == rust_part[j] {
            (i, j) = (i + 1, j + 1);
        } else if lengths[(i + 1) * width + j] >= lengths[i * width + j + 1] {
            java_left.push(start + i);
            i += 1;
        } else {
            rust_left.push(start + j);
            j += 1;
        }
    }
    java_left.extend(start + i..start + java_part.len());
    rust_left.extend(start + j..start + rust_part.len());
    (java_left, rust_left)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(name: &str, count: i32) -> Tree {
        Tree::Map(
            "Item".to_owned(),
            vec![("name".to_owned(), Tree::leaf(name)), ("count".to_owned(), Tree::leaf(count))],
        )
    }

    fn lines(java: &[Tree], rust: &[Tree]) -> Vec<String> {
        diff("Items", &Tree::List(java.to_vec()), &Tree::List(rust.to_vec()))
            .into_iter()
            .map(|it| format!("{} {:?} {:?}", it.path, it.java.as_deref(), it.rust.as_deref()))
            .collect()
    }

    #[test]
    fn a_missing_element_does_not_shift_the_others() {
        let java = [item("a", 1), item("b", 2), item("c", 3), item("d", 4)];
        assert!(lines(&java, &java).is_empty());
        let rust = [item("a", 1), item("c", 3), item("d", 5), item("e", 6)];
        assert_eq!(
            lines(&java, &rust),
            [
                r#"Items[b] Some("Item{name: b, count: 2}") None"#,
                r#"Items[d].count Some("4") Some("5")"#,
                r#"Items[e] None Some("Item{name: e, count: 6}")"#,
            ]
        );
    }

    #[test]
    fn another_order_is_one_difference() {
        let java = [item("a", 1), item("b", 2), item("c", 3)];
        let rust = [item("b", 2), item("c", 3), item("a", 1)];
        assert_eq!(
            lines(&java, &rust),
            [r#"Items order of 1 elements Some("0: Item{name: a, count: 1}") Some("2: the same")"#]
        );
    }
}
