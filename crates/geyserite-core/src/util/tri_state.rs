//! TriState enum for representing boolean values with an unset state
//!
//! Ported from: org/geysermc/geyser/api/util/TriState.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/util/TriState.java
//!
//! This is a way to represent a boolean, but with a non-set value added.
//! Inspired by adventure's TriState.

/// Represents a boolean value that may or may not be set.
///
/// This is useful for configuration options where the absence of a value
/// should be distinguished from an explicit true or false.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TriState {
    /// Describes a value that is not set, null, or not present.
    #[default]
    NotSet,
    /// Describes a true value.
    True,
    /// Describes a false value.
    False,
}

impl TriState {
    /// Converts the TriState to an Option<bool>.
    ///
    /// # Returns
    /// - `Some(true)` for `TriState::True`
    /// - `Some(false)` for `TriState::False`
    /// - `None` for `TriState::NotSet`
    pub fn to_bool(self) -> Option<bool> {
        match self {
            TriState::True => Some(true),
            TriState::False => Some(false),
            TriState::NotSet => None,
        }
    }

    /// Creates a TriState from an Option<bool>.
    ///
    /// # Arguments
    /// * `value` - The optional boolean value
    ///
    /// # Returns
    /// - `TriState::True` for `Some(true)`
    /// - `TriState::False` for `Some(false)`
    /// - `TriState::NotSet` for `None`
    pub fn from_option(value: Option<bool>) -> Self {
        match value {
            Some(true) => TriState::True,
            Some(false) => TriState::False,
            None => TriState::NotSet,
        }
    }

    /// Creates a TriState from a primitive boolean.
    ///
    /// # Arguments
    /// * `value` - The boolean value
    ///
    /// # Returns
    /// - `TriState::True` for `true`
    /// - `TriState::False` for `false`
    pub fn from_bool(value: bool) -> Self {
        if value {
            TriState::True
        } else {
            TriState::False
        }
    }

    /// Returns true if this TriState is set (not `NotSet`).
    pub fn is_set(self) -> bool {
        self != TriState::NotSet
    }

    /// Returns the boolean value, or the default if not set.
    ///
    /// # Arguments
    /// * `default` - The default value to return if not set
    pub fn or(self, default: bool) -> bool {
        self.to_bool().unwrap_or(default)
    }
}

impl From<bool> for TriState {
    fn from(value: bool) -> Self {
        TriState::from_bool(value)
    }
}

impl From<Option<bool>> for TriState {
    fn from(value: Option<bool>) -> Self {
        TriState::from_option(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_to_bool() {
        assert_eq!(TriState::True.to_bool(), Some(true));
        assert_eq!(TriState::False.to_bool(), Some(false));
        assert_eq!(TriState::NotSet.to_bool(), None);
    }

    #[test]
    fn test_from_option() {
        assert_eq!(TriState::from_option(Some(true)), TriState::True);
        assert_eq!(TriState::from_option(Some(false)), TriState::False);
        assert_eq!(TriState::from_option(None), TriState::NotSet);
    }

    #[test]
    fn test_from_bool() {
        assert_eq!(TriState::from_bool(true), TriState::True);
        assert_eq!(TriState::from_bool(false), TriState::False);
    }

    #[test]
    fn test_is_set() {
        assert!(TriState::True.is_set());
        assert!(TriState::False.is_set());
        assert!(!TriState::NotSet.is_set());
    }

    #[test]
    fn test_or() {
        assert!(TriState::True.or(false));
        assert!(!TriState::False.or(true));
        assert!(TriState::NotSet.or(true));
        assert!(!TriState::NotSet.or(false));
    }

    #[test]
    fn test_default() {
        assert_eq!(TriState::default(), TriState::NotSet);
    }
}
