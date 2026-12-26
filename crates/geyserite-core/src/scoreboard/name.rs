//! The name of a player or a team, or the uuid of another entity
//!
//! No Java counterpart: Java has them for each player.

use std::borrow::Borrow;
use std::cmp::Ordering;
use std::hash::{Hash, Hasher};
use std::ops::Deref;
use std::sync::LazyLock;

use crate::util::interner::{Interned, Interner};

/// Everybody on a server gets the same teams and scores
static NAMES: LazyLock<Interner<Box<str>>> = LazyLock::new(Interner::default);

/// A text that is there once for all sessions. It is compared and found like any other.
#[derive(Clone)]
pub struct Name(Interned<Box<str>>);

impl From<&str> for Name {
    fn from(name: &str) -> Self {
        Self(NAMES.intern(name.into()))
    }
}

impl Deref for Name {
    type Target = str;

    fn deref(&self) -> &str {
        &self.0
    }
}

impl Borrow<str> for Name {
    fn borrow(&self) -> &str {
        self
    }
}

impl PartialEq for Name {
    fn eq(&self, other: &Self) -> bool {
        Interned::ptr_eq(&self.0, &other.0) || **self == **other
    }
}

impl Eq for Name {}

impl PartialOrd for Name {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Name {
    fn cmp(&self, other: &Self) -> Ordering {
        (**self).cmp(&**other)
    }
}

/// The same as of a `str`, or `Borrow` would find nothing
impl Hash for Name {
    fn hash<H: Hasher>(&self, state: &mut H) {
        (**self).hash(state);
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, HashMap};

    use super::*;

    #[test]
    fn names_are_shared_and_found_by_their_text() {
        let name = Name::from("a shared name");
        assert!(Interned::ptr_eq(&name.0, &Name::from("a shared name").0));
        assert!(HashMap::from([(name.clone(), 1)]).contains_key("a shared name"));
        assert!(BTreeMap::from([(name, 1)]).contains_key("a shared name"));
    }
}
