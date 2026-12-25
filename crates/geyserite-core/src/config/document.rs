//! A YAML file with its comments, which serde_yaml doesn't keep.
//!
//! Ported from: org/geysermc/geyser/configuration/ConfigurationCommentMover.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/configuration/ConfigurationCommentMover.java

use std::collections::BTreeMap;

use serde_yaml::{Mapping, Value};

/// The names of an option and the sections it is in, joined with dots.
fn join(path: &[&str]) -> String {
    path.join(".")
}

#[derive(Debug, Clone, Default)]
pub(super) struct Document {
    pub root: Value,
    /// The comment above an option, by its joined path. Lines carry neither indentation nor `#`.
    comments: BTreeMap<String, String>,
}

impl Document {
    pub fn parse(text: &str) -> Result<Self, serde_yaml::Error> {
        Ok(Self { root: serde_yaml::from_str(text)?, comments: read_comments(text) })
    }

    /// `root` with the comments of `self`.
    pub fn with_root(&self, root: Value) -> Self {
        Self { root, comments: self.comments.clone() }
    }

    /// Replaces the comments of options that `other` comments as well.
    ///
    /// Ported from: `ConfigurationCommentMover.moveComments`
    pub fn move_comments(&mut self, other: &Document) {
        self.comments.extend(other.comments.clone());
    }

    pub fn comment(&self, path: &[&str]) -> Option<&str> {
        self.comments.get(&join(path)).map(String::as_str)
    }

    pub fn remove_comment(&mut self, path: &[&str]) {
        self.comments.remove(&join(path));
    }

    pub fn get(&self, path: &[&str]) -> Option<&Value> {
        path.iter().try_fold(&self.root, |section, name| section.get(*name))
    }

    /// Sets an option and creates the sections it is in.
    pub fn set(&mut self, path: &[&str], value: impl Into<Value>) {
        let mut section = &mut self.root;
        for name in path {
            if !section.is_mapping() {
                *section = Value::Mapping(Mapping::new());
            }
            section = section.as_mapping_mut().expect("made one").entry((*name).into()).or_insert(Value::Null);
        }
        *section = value.into();
    }

    pub fn remove(&mut self, path: &[&str]) -> Option<Value> {
        let (name, sections) = path.split_last()?;
        let section = sections.iter().try_fold(&mut self.root, |section, name| section.get_mut(*name))?;
        section.as_mapping_mut()?.shift_remove(*name)
    }

    /// Moves an option or a section with its comments, if there is one.
    pub fn rename(&mut self, from: &[&str], to: &[&str]) {
        let Some(value) = self.remove(from) else { return };
        self.set(to, value);
        let (from, to) = (join(from), join(to));
        let inside = format!("{from}.");
        let moved: Vec<String> =
            self.comments.keys().filter(|path| **path == from || path.starts_with(&inside)).cloned().collect();
        for path in moved {
            let comment = self.comments.remove(&path).expect("just listed");
            self.comments.insert(format!("{to}{}", &path[from.len()..]), comment);
        }
    }

    /// The file, below `header`, laid out as Configurate does: an empty line above every comment
    /// but the first one of a section.
    pub fn write(&self, header: &str) -> String {
        let mut text = String::new();
        for line in header.lines() {
            text.push_str(&format!("# {line}\n"));
        }
        text.push('\n');
        if let Value::Mapping(root) = &self.root {
            self.write_section(root, &mut Vec::new(), &mut text);
        }
        text
    }

    fn write_section<'a>(&self, section: &'a Mapping, path: &mut Vec<&'a str>, text: &mut String) {
        let indent = "  ".repeat(path.len());
        for (index, (name, value)) in section.iter().enumerate() {
            let Some(name) = name.as_str() else { continue };
            path.push(name);
            if let Some(comment) = self.comment(path) {
                if index > 0 {
                    text.push('\n');
                }
                for line in comment.lines() {
                    text.push_str(&format!("{indent}# {line}\n"));
                }
            }
            match value {
                Value::Mapping(inner) if !inner.is_empty() => {
                    text.push_str(&format!("{indent}{name}:\n"));
                    self.write_section(inner, path, text);
                }
                Value::Mapping(_) => text.push_str(&format!("{indent}{name}: {{}}\n")),
                Value::Sequence(items) if !items.is_empty() => {
                    text.push_str(&format!("{indent}{name}:\n"));
                    for item in items {
                        text.push_str(&format!("{indent}  - {}\n", scalar(item)));
                    }
                }
                Value::Sequence(_) => text.push_str(&format!("{indent}{name}: []\n")),
                value => text.push_str(&format!("{indent}{name}: {}\n", scalar(value))),
            }
            path.pop();
        }
    }
}

/// A value on one line, with quotes where they are needed.
fn scalar(value: &Value) -> String {
    match value {
        // serde_yaml would use several lines. A JSON string is a YAML one as well.
        Value::String(text) if text.contains('\n') => serde_json::Value::from(text.as_str()).to_string(),
        value => serde_yaml::to_string(value).map(|text| text.trim_end().to_owned()).unwrap_or_default(),
    }
}

/// The comments that stand above the options of a file, by the path of the option.
fn read_comments(text: &str) -> BTreeMap<String, String> {
    let mut comments = BTreeMap::new();
    // The options around the current line, with their indentation
    let mut path: Vec<(usize, &str)> = Vec::new();
    let mut comment: Vec<&str> = Vec::new();
    let mut seen_option = false;
    for line in text.lines() {
        let content = line.trim_start();
        let indent = line.len() - content.len();
        if content.is_empty() {
            // The first block is the header of the file, not the comment of its first option
            if !seen_option {
                comment.clear();
            }
        } else if let Some(line) = content.strip_prefix('#') {
            comment.push(line.strip_prefix(' ').unwrap_or(line));
        } else {
            seen_option = true;
            let above = std::mem::take(&mut comment);
            let Some((name, rest)) = content.split_once(':') else { continue };
            if content.starts_with('-') || !(rest.is_empty() || rest.starts_with(' ')) {
                continue;
            }
            while path.last().is_some_and(|(outer, _)| *outer >= indent) {
                path.pop();
            }
            path.push((indent, name.trim_matches(['"', '\''])));
            if !above.is_empty() {
                let names: Vec<&str> = path.iter().map(|(_, name)| *name).collect();
                comments.insert(join(&names), above.join("\n"));
            }
        }
    }
    comments
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_what_it_read() {
        let text = "# Header\n\n# One\n# more\na:\n  # Two\n  b: ''\n  c: 1\n\n  # Three\n  d:\n    - x\n    - 'y: z'\n\n# Four\ne: []\nf: {}\n";
        let document = Document::parse(text).unwrap();
        assert_eq!(document.comment(&["a"]), Some("One\nmore"));
        assert_eq!(document.comment(&["a", "b"]), Some("Two"));
        assert_eq!(document.comment(&["a", "c"]), None);
        assert_eq!(document.write("Header"), text);
    }

    #[test]
    fn moves_comments_with_their_options() {
        let mut document = Document::parse("# A\na:\n  # B\n  b: 1\n").unwrap();
        document.rename(&["a"], &["x", "y"]);
        assert_eq!(document.get(&["x", "y", "b"]), Some(&Value::from(1)));
        assert_eq!(document.get(&["a"]), None);
        assert_eq!(document.comment(&["x", "y"]), Some("A"));
        assert_eq!(document.comment(&["x", "y", "b"]), Some("B"));
    }

    #[test]
    fn keeps_several_lines_in_a_value() {
        let mut document = Document::default();
        document.set(&["motd"], "one\ntwo");
        let text = document.write("");
        assert_eq!(Document::parse(&text).unwrap().get(&["motd"]), Some(&Value::from("one\ntwo")));
    }
}
