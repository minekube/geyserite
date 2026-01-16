//! Provider supplier interface
//!
//! Ported from: org/geysermc/geyser/registry/provider/ProviderSupplier.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/provider/ProviderSupplier.java

use std::any::Any;
use std::sync::Arc;

/// A supplier that creates provider instances with optional arguments
///
/// This trait is used to create providers dynamically with arguments.
/// In Java, this uses Object varargs; in Rust we use a type-erased approach.
pub trait ProviderSupplier: Send + Sync {
    /// Creates a provider instance with the given arguments
    ///
    /// # Arguments
    ///
    /// * `args` - Variable arguments for creating the provider
    ///
    /// # Returns
    ///
    /// The created provider instance (type-erased)
    fn create(&self, args: &[Arc<dyn Any + Send + Sync>]) -> Arc<dyn Any + Send + Sync>;
}

/// Implement ProviderSupplier for closures
impl<F> ProviderSupplier for F
where
    F: Fn(&[Arc<dyn Any + Send + Sync>]) -> Arc<dyn Any + Send + Sync> + Send + Sync,
{
    fn create(&self, args: &[Arc<dyn Any + Send + Sync>]) -> Arc<dyn Any + Send + Sync> {
        self(args)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Mock provider supplier for testing
    struct MockProviderSupplier {
        create_count: std::sync::atomic::AtomicUsize,
    }

    impl ProviderSupplier for MockProviderSupplier {
        fn create(&self, _args: &[Arc<dyn Any + Send + Sync>]) -> Arc<dyn Any + Send + Sync> {
            self.create_count
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Arc::new(42) as Arc<dyn Any + Send + Sync>
        }
    }

    #[test]
    fn test_provider_supplier_create() {
        let supplier = MockProviderSupplier {
            create_count: std::sync::atomic::AtomicUsize::new(0),
        };

        let args: Vec<Arc<dyn Any + Send + Sync>> = vec![];
        let result = supplier.create(&args);

        assert!(result.is::<i32>());
        assert_eq!(
            supplier
                .create_count
                .load(std::sync::atomic::Ordering::SeqCst),
            1
        );
    }

    #[test]
    fn test_provider_supplier_with_args() {
        let supplier = MockProviderSupplier {
            create_count: std::sync::atomic::AtomicUsize::new(0),
        };

        let args: Vec<Arc<dyn Any + Send + Sync>> =
            vec![Arc::new("test".to_string()), Arc::new(123)];
        let result = supplier.create(&args);

        assert!(result.is::<i32>());
        assert_eq!(
            supplier
                .create_count
                .load(std::sync::atomic::Ordering::SeqCst),
            1
        );
    }

    #[test]
    fn test_provider_supplier_multiple_calls() {
        let supplier = MockProviderSupplier {
            create_count: std::sync::atomic::AtomicUsize::new(0),
        };

        let args: Vec<Arc<dyn Any + Send + Sync>> = vec![];

        let _r1 = supplier.create(&args);
        let _r2 = supplier.create(&args);
        let _r3 = supplier.create(&args);

        assert_eq!(
            supplier
                .create_count
                .load(std::sync::atomic::Ordering::SeqCst),
            3
        );
    }
}
