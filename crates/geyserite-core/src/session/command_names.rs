//! The names of the commands of a server
//!
//! Java has two lists of names for every player. With many plugins these are 2,000 names, and
//! players of a server mostly have the same ones. They are only needed when a dialog runs a command.
//!
//! No Java counterpart: the lists are part of the session there, one for each player

use std::sync::{Arc, Weak};

use parking_lot::Mutex;

/// What players have now. There are only a few different ones, about one for each rank of a server.
static KNOWN: Mutex<Vec<Weak<str>>> = Mutex::new(Vec::new());

/// Names with a space behind each
#[derive(Debug, Default)]
pub struct CommandNames(String);

impl CommandNames {
    /// The name of a command that is run ends at the first space, so nobody asks for others
    pub fn add(&mut self, name: &str) {
        if !name.contains(' ') {
            self.0.push_str(name);
            self.0.push(' ');
        }
    }

    pub fn share(self) -> SharedCommandNames {
        let mut known = KNOWN.lock();
        known.retain(|names| names.strong_count() > 0);
        let same = known.iter().filter_map(Weak::upgrade).find(|names| **names == *self.0);
        SharedCommandNames(same.unwrap_or_else(|| {
            let names = Arc::from(self.0);
            known.push(Arc::downgrade(&names));
            names
        }))
    }
}

impl<'a> FromIterator<&'a str> for CommandNames {
    fn from_iter<T: IntoIterator<Item = &'a str>>(names: T) -> Self {
        let mut all = Self::default();
        names.into_iter().for_each(|name| all.add(name));
        all
    }
}

#[derive(Debug, Clone, Default)]
pub struct SharedCommandNames(Arc<str>);

impl SharedCommandNames {
    pub fn contains(&self, name: &str) -> bool {
        self.0.split_terminator(' ').any(|known| known == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_with_the_same_commands_share_the_names() {
        let names = |names: &[&str]| names.iter().copied().collect::<CommandNames>().share();
        let one = names(&["shared:a", "shared:b"]);
        let other = names(&["shared:a", "shared:b"]);
        let operator = names(&["shared:a", "shared:b", "shared:stop"]);
        assert!(Arc::ptr_eq(&one.0, &other.0));
        assert!(!Arc::ptr_eq(&one.0, &operator.0));
        assert!(operator.contains("shared:stop") && !one.contains("shared:stop"));

        let address = Arc::downgrade(&operator.0);
        drop(operator);
        names(&["shared:c"]);
        let forgotten = KNOWN.lock().iter().all(|names| !Weak::ptr_eq(names, &address));
        assert!(forgotten, "nobody has it anymore");
    }

    #[test]
    fn only_whole_names_are_found() {
        let names = ["say", "minecraft:say", "two words"].into_iter().collect::<CommandNames>().share();
        assert!(names.contains("say") && names.contains("minecraft:say"));
        assert!(!names.contains("sa") && !names.contains("") && !names.contains("words"));
        assert!(!SharedCommandNames::default().contains(""));
    }
}
