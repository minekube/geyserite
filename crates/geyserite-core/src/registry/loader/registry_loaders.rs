//! Common registry loaders and utility methods
//!
//! Ported from: org/geysermc/geyser/registry/loader/RegistryLoaders.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/loader/RegistryLoaders.java

use super::RegistryLoader;

/// Holds common RegistryLoaders or utility methods surrounding them
pub struct RegistryLoaders;

impl RegistryLoaders {
    /// Wraps the surrounding supplier function in a RegistryLoader which does
    /// not take in any input value
    ///
    /// # Arguments
    /// * `supplier` - A function that supplies the value
    ///
    /// # Returns
    /// A RegistryLoader wrapping the given supplier
    pub fn empty<V, F>(supplier: F) -> impl RegistryLoader<(), V>
    where
        F: Fn() -> V,
    {
        EmptyLoader { supplier }
    }

    /// Returns a RegistryLoader which has not taken in any input value
    ///
    /// # Returns
    /// A RegistryLoader that is yet to contain a value (returns None)
    pub fn uninitialized<I, V>() -> impl RegistryLoader<I, Option<V>> {
        UninitializedLoader {
            _phantom: std::marker::PhantomData,
        }
    }
}

/// A loader that wraps a supplier function
struct EmptyLoader<F> {
    supplier: F,
}

impl<V, F> RegistryLoader<(), V> for EmptyLoader<F>
where
    F: Fn() -> V,
{
    fn load(&self, _: ()) -> V {
        (self.supplier)()
    }
}

/// A loader that always returns None by design (uninitialized registry).
struct UninitializedLoader<I, V> {
    _phantom: std::marker::PhantomData<(I, V)>,
}

impl<I, V> RegistryLoader<I, Option<V>> for UninitializedLoader<I, V> {
    /// Returns None by design - this loader represents an uninitialized registry entry.
    fn load(&self, _input: I) -> Option<V> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_empty_loader() {
        let loader = RegistryLoaders::empty(|| 42);
        assert_eq!(loader.load(()), 42);
    }

    #[test]
    fn test_uninitialized_loader() {
        let loader = RegistryLoaders::uninitialized::<String, i32>();
        assert_eq!(loader.load("test".to_string()), None);
    }
}
