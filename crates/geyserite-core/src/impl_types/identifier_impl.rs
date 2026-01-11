//! Identifier implementation
//!
//! Ported from: org/geysermc/geyser/impl/IdentifierImpl.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/impl/IdentifierImpl.java

use geyserite_api::util::Identifier;
pub use geyserite_api::util::IdentifierError;

/// Implementation of Identifier - simply re-exports the API Identifier type
///
/// In Java, this wraps Adventure's Key. In Rust, we use the API's Identifier struct directly.
///
/// Ported from: org/geysermc/geyser/impl/IdentifierImpl.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/impl/IdentifierImpl.java
pub type IdentifierImpl = Identifier;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_identifier_impl() {
        let id = IdentifierImpl::new("minecraft", "stone").unwrap();
        assert_eq!(id.namespace(), "minecraft");
        assert_eq!(id.path(), "stone");
        assert!(id.is_vanilla());
    }

    #[test]
    fn test_parse() {
        let id = IdentifierImpl::parse("geysermc:custom").unwrap();
        assert_eq!(id.namespace(), "geysermc");
        assert_eq!(id.path(), "custom");
        assert!(!id.is_vanilla());
    }
}
