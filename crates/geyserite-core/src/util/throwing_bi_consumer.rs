//! Throwing bi-consumer functional interface
//!
//! Ported from: org/geysermc/geyser/util/ThrowingBiConsumer.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/ThrowingBiConsumer.java

/// A bi-consumer that can throw exceptions
///
/// This is a Rust equivalent of Java's BiConsumer but allows fallible operations.
/// In Rust we typically use Result types instead, so this trait uses Result.
pub trait ThrowingBiConsumer<T, U, E> {
    /// Accept two values and potentially return an error
    fn accept(&mut self, t: T, u: U) -> Result<(), E>;
}

/// Implement for any FnMut that returns Result
impl<T, U, E, F> ThrowingBiConsumer<T, U, E> for F
where
    F: FnMut(T, U) -> Result<(), E>,
{
    fn accept(&mut self, t: T, u: U) -> Result<(), E> {
        self(t, u)
    }
}
