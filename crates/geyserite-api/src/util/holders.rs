//! Direct registry-entry or registry-tag holder sets.
//!
//! Ported from:
//! - org/geysermc/geyser/api/util/Holders.java
//! - org/geysermc/geyser/impl/HoldersImpl.java
//!
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/util/Holders.java

use std::fmt;

use super::{GenericBuilder, Identifier};

/// A set of registry holders represented by explicit entries or one tag.
///
/// This mirrors Java's `HoldersImpl`: a value contains either one-or-more
/// identifiers or exactly one tag, never both.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Holders {
    /// Explicit registry entry identifiers.
    Entries(Vec<Identifier>),
    /// One registry tag identifier.
    Tag(Identifier),
}

impl Holders {
    /// Create a holder set with one explicit identifier.
    pub fn of(identifier: Identifier) -> Self {
        Self::builder().with(identifier).build()
    }

    /// Create a holder set from explicit identifiers.
    pub fn of_many(identifiers: impl IntoIterator<Item = Identifier>) -> Result<Self, HoldersBuildError> {
        let mut builder = Self::builder();
        for identifier in identifiers {
            builder = builder.with(identifier);
        }
        builder.try_build()
    }

    /// Create a holder set containing one tag.
    pub fn of_tag(tag: Identifier) -> Self {
        Self::builder().tag(tag).build()
    }

    /// Begin constructing a holder set.
    ///
    /// Java obtains this builder from its API provider registry. The standalone
    /// Rust API constructs the same concrete builder directly; its invariants
    /// are enforced before any holder reaches registry conversion.
    pub fn builder() -> HoldersBuilder {
        HoldersBuilder::default()
    }

    /// Explicit entry identifiers, if this is not tag-backed.
    pub fn entries(&self) -> Option<&[Identifier]> {
        match self {
            Self::Entries(entries) => Some(entries),
            Self::Tag(_) => None,
        }
    }

    /// Tag identifier, if this is tag-backed.
    pub fn tag(&self) -> Option<&Identifier> {
        match self {
            Self::Entries(_) => None,
            Self::Tag(tag) => Some(tag),
        }
    }
}

/// Builder for [`Holders`].
#[derive(Debug, Default)]
pub struct HoldersBuilder {
    identifiers: Vec<Identifier>,
    tag: Option<Identifier>,
}

impl HoldersBuilder {
    /// Add an explicit entry.
    ///
    /// Fails exactly when Java's `HoldersImpl.Builder.with` would reject an
    /// entry because the builder already represents a tag.
    pub fn with(mut self, identifier: Identifier) -> Self {
        assert!(self.tag.is_none(), "holders uses a tag");
        self.identifiers.push(identifier);
        self
    }

    /// Set the sole registry tag.
    ///
    /// Fails exactly when Java's `HoldersImpl.Builder.tag` would reject a tag
    /// after explicit entries were configured.
    pub fn tag(mut self, tag: Identifier) -> Self {
        assert!(self.identifiers.is_empty(), "holders uses a single identifier or a list thereof");
        self.tag = Some(tag);
        self
    }

    /// Fallibly finish this builder without panicking for an empty value.
    pub fn try_build(self) -> Result<Holders, HoldersBuildError> {
        if self.identifiers.is_empty() {
            self.tag.map(Holders::Tag).ok_or(HoldersBuildError::Empty)
        } else {
            Ok(Holders::Entries(self.identifiers))
        }
    }

    /// Finish this builder.
    ///
    /// Java's `build` calls `Objects.requireNonNull` for an empty builder; the
    /// panic here preserves that API contract. [`Self::try_build`] is provided
    /// for callers that need recoverable validation at an input boundary.
    pub fn build(self) -> Holders {
        self.try_build()
            .expect("must have at least a single identifier or a tag")
    }
}

impl GenericBuilder<Holders> for HoldersBuilder {
    fn build(self) -> Holders {
        HoldersBuilder::build(self)
    }
}

/// Error returned when a holder builder has neither entries nor a tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoldersBuildError {
    /// Neither `with` nor `tag` was called.
    Empty,
}

impl fmt::Display for HoldersBuildError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => formatter.write_str("must have at least a single identifier or a tag"),
        }
    }
}

impl std::error::Error for HoldersBuildError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(path: &str) -> Identifier {
        Identifier::minecraft(path).expect("test identifier is valid")
    }

    #[test]
    fn direct_holders_preserve_entry_order() {
        let holders = Holders::of_many([id("iron_ingot"), id("gold_ingot")]).unwrap();
        assert_eq!(holders.entries().unwrap(), &[id("iron_ingot"), id("gold_ingot")]);
        assert!(holders.tag().is_none());
    }

    #[test]
    fn tag_holders_are_distinct_from_direct_entries() {
        let holders = Holders::of_tag(id("repairs_iron_armor"));
        assert_eq!(holders.tag(), Some(&id("repairs_iron_armor")));
        assert!(holders.entries().is_none());
    }

    #[test]
    fn empty_builder_has_recoverable_error() {
        assert_eq!(Holders::builder().try_build(), Err(HoldersBuildError::Empty));
    }

    #[test]
    #[should_panic(expected = "holders uses a tag")]
    fn entries_cannot_follow_a_tag() {
        let _ = Holders::builder().tag(id("tools")).with(id("stick"));
    }

    #[test]
    #[should_panic(expected = "holders uses a single identifier or a list thereof")]
    fn tag_cannot_follow_entries() {
        let _ = Holders::builder().with(id("stick")).tag(id("tools"));
    }
}
