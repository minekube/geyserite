//! Common builder contract for API values.
//!
//! Ported from: org/geysermc/geyser/api/util/GenericBuilder.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/util/GenericBuilder.java

/// A builder that produces a value of type `T`.
///
/// This is the direct Rust counterpart to Java's `GenericBuilder<T>`. Concrete
/// API builders may also expose an inherent `build` method so callers do not
/// need to import this trait just to finish a builder chain.
pub trait GenericBuilder<T> {
    /// Build the configured value.
    fn build(self) -> T;
}
