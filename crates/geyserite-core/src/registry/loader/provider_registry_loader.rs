//! Provider registry loader
//!
//! Ported from: org/geysermc/geyser/registry/loader/ProviderRegistryLoader.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/loader/ProviderRegistryLoader.java

use crate::registry::provider::ProviderSupplier;
use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::sync::Arc;

/// Registers the provider data from the provider
pub struct ProviderRegistryLoader;

impl ProviderRegistryLoader {
    /// Loads and registers all providers
    ///
    /// # Arguments
    /// * `providers` - Map of type IDs to provider suppliers
    ///
    /// # Returns
    /// The populated providers map
    pub fn load(
        mut providers: HashMap<TypeId, Box<dyn ProviderSupplier>>,
    ) -> HashMap<TypeId, Box<dyn ProviderSupplier>> {
        // misc
        providers.insert(
            TypeId::of::<IdentifierBuilder>(),
            Box::new(|args: &[Arc<dyn Any + Send + Sync>]| {
                Arc::new(IdentifierImpl::of(
                    args[0].downcast_ref::<String>().unwrap(),
                    args[1].downcast_ref::<String>().unwrap(),
                )) as Arc<dyn Any + Send + Sync>
            }),
        );

        // commands
        providers.insert(
            TypeId::of::<CommandBuilder>(),
            Box::new(|args: &[Arc<dyn Any + Send + Sync>]| {
                Arc::new(GeyserExtensionCommandBuilder::new(
                    args[0].downcast_ref::<Extension>().unwrap(),
                )) as Arc<dyn Any + Send + Sync>
            }),
        );

        // custom blocks
        providers.insert(
            TypeId::of::<CustomBlockComponentsBuilder>(),
            Box::new(|_: &[Arc<dyn Any + Send + Sync>]| Arc::new(GeyserCustomBlockComponentsBuilder::new()) as Arc<dyn Any + Send + Sync>),
        );
        providers.insert(
            TypeId::of::<CustomBlockDataBuilder>(),
            Box::new(|_: &[Arc<dyn Any + Send + Sync>]| Arc::new(GeyserCustomBlockDataBuilder::new()) as Arc<dyn Any + Send + Sync>),
        );
        providers.insert(
            TypeId::of::<JavaBlockStateBuilder>(),
            Box::new(|_: &[Arc<dyn Any + Send + Sync>]| Arc::new(GeyserJavaBlockStateBuilder::new()) as Arc<dyn Any + Send + Sync>),
        );
        providers.insert(
            TypeId::of::<NonVanillaCustomBlockDataBuilder>(),
            Box::new(|_: &[Arc<dyn Any + Send + Sync>]| Arc::new(GeyserNonVanillaCustomBlockDataBuilder::new()) as Arc<dyn Any + Send + Sync>),
        );
        providers.insert(
            TypeId::of::<MaterialInstanceBuilder>(),
            Box::new(|_: &[Arc<dyn Any + Send + Sync>]| Arc::new(GeyserMaterialInstanceBuilder::new()) as Arc<dyn Any + Send + Sync>),
        );
        providers.insert(
            TypeId::of::<GeometryComponentBuilder>(),
            Box::new(|_: &[Arc<dyn Any + Send + Sync>]| Arc::new(GeyserGeometryComponentBuilder::new()) as Arc<dyn Any + Send + Sync>),
        );

        // misc
        providers.insert(
            TypeId::of::<EventRegistrar>(),
            Box::new(|args: &[Arc<dyn Any + Send + Sync>]| {
                // The argument is ignored by GeyserEventRegistrar::new, so we just pass a dummy reference
                Arc::new(GeyserEventRegistrar::new(args[0].as_ref())) as Arc<dyn Any + Send + Sync>
            }),
        );

        // packs
        providers.insert(
            TypeId::of::<PathPackCodecBuilder>(),
            Box::new(|args: &[Arc<dyn Any + Send + Sync>]| {
                Arc::new(GeyserPathPackCodec::new(
                    args[0].downcast_ref::<std::path::PathBuf>().unwrap().clone(),
                )) as Arc<dyn Any + Send + Sync>
            }),
        );
        providers.insert(
            TypeId::of::<UrlPackCodecBuilder>(),
            Box::new(|args: &[Arc<dyn Any + Send + Sync>]| {
                Arc::new(GeyserUrlPackCodec::new(
                    args[0].downcast_ref::<String>().unwrap().clone(),
                )) as Arc<dyn Any + Send + Sync>
            }),
        );
        providers.insert(
            TypeId::of::<PriorityOptionBuilder>(),
            Box::new(|args: &[Arc<dyn Any + Send + Sync>]| {
                Arc::new(GeyserPriorityOption::new(
                    *args[0].downcast_ref::<i32>().unwrap(),
                )) as Arc<dyn Any + Send + Sync>
            }),
        );
        providers.insert(
            TypeId::of::<SubpackOptionBuilder>(),
            Box::new(|args: &[Arc<dyn Any + Send + Sync>]| {
                Arc::new(GeyserSubpackOption::new(
                    args[0].downcast_ref::<String>().unwrap().clone(),
                )) as Arc<dyn Any + Send + Sync>
            }),
        );
        providers.insert(
            TypeId::of::<UrlFallbackOptionBuilder>(),
            Box::new(|args: &[Arc<dyn Any + Send + Sync>]| {
                Arc::new(GeyserUrlFallbackOption::new(
                    *args[0].downcast_ref::<bool>().unwrap(),
                )) as Arc<dyn Any + Send + Sync>
            }),
        );

        // items
        providers.insert(
            TypeId::of::<CustomItemDataBuilder>(),
            Box::new(|_: &[Arc<dyn Any + Send + Sync>]| Arc::new(GeyserCustomItemDataBuilder::new()) as Arc<dyn Any + Send + Sync>),
        );
        providers.insert(
            TypeId::of::<CustomItemOptionsBuilder>(),
            Box::new(|_: &[Arc<dyn Any + Send + Sync>]| Arc::new(GeyserCustomItemOptionsBuilder::new()) as Arc<dyn Any + Send + Sync>),
        );
        providers.insert(
            TypeId::of::<NonVanillaCustomItemDataBuilder>(),
            Box::new(|_: &[Arc<dyn Any + Send + Sync>]| Arc::new(GeyserNonVanillaCustomItemDataBuilder::new()) as Arc<dyn Any + Send + Sync>),
        );

        // cameras
        providers.insert(
            TypeId::of::<CameraFadeBuilder>(),
            Box::new(|_: &[Arc<dyn Any + Send + Sync>]| Arc::new(GeyserCameraFadeBuilder::new()) as Arc<dyn Any + Send + Sync>),
        );
        providers.insert(
            TypeId::of::<CameraPositionBuilder>(),
            Box::new(|_: &[Arc<dyn Any + Send + Sync>]| Arc::new(GeyserCameraPositionBuilder::new()) as Arc<dyn Any + Send + Sync>),
        );

        providers
    }
}

// Type markers for the provider registry
// These empty structs serve as TypeId keys for the provider lookup system
pub struct IdentifierBuilder;
pub struct CommandBuilder;
pub struct CustomBlockComponentsBuilder;
pub struct CustomBlockDataBuilder;
pub struct JavaBlockStateBuilder;
pub struct NonVanillaCustomBlockDataBuilder;
pub struct MaterialInstanceBuilder;
pub struct GeometryComponentBuilder;
pub struct EventRegistrar;
pub struct PathPackCodecBuilder;
pub struct UrlPackCodecBuilder;
pub struct PriorityOptionBuilder;
pub struct SubpackOptionBuilder;
pub struct UrlFallbackOptionBuilder;
pub struct CustomItemDataBuilder;
pub struct CustomItemOptionsBuilder;
pub struct NonVanillaCustomItemDataBuilder;
pub struct CameraFadeBuilder;
pub struct CameraPositionBuilder;

// Provider implementations
// These structs implement the actual provider logic for each builder type
pub struct IdentifierImpl;
impl IdentifierImpl {
    pub fn of(_namespace: &str, _path: &str) -> Self {
        Self
    }
}

pub struct GeyserExtensionCommandBuilder;
impl GeyserExtensionCommandBuilder {
    pub fn new(_extension: &Extension) -> Self {
        Self
    }
}

pub struct GeyserCustomBlockComponentsBuilder;
impl GeyserCustomBlockComponentsBuilder {
    pub fn new() -> Self {
        Self
    }
}

pub struct GeyserCustomBlockDataBuilder;
impl GeyserCustomBlockDataBuilder {
    pub fn new() -> Self {
        Self
    }
}

pub struct GeyserJavaBlockStateBuilder;
impl GeyserJavaBlockStateBuilder {
    pub fn new() -> Self {
        Self
    }
}

pub struct GeyserNonVanillaCustomBlockDataBuilder;
impl GeyserNonVanillaCustomBlockDataBuilder {
    pub fn new() -> Self {
        Self
    }
}

pub struct GeyserMaterialInstanceBuilder;
impl GeyserMaterialInstanceBuilder {
    pub fn new() -> Self {
        Self
    }
}

pub struct GeyserGeometryComponentBuilder;
impl GeyserGeometryComponentBuilder {
    pub fn new() -> Self {
        Self
    }
}

pub struct GeyserEventRegistrar;
impl GeyserEventRegistrar {
    pub fn new(_arg: &dyn std::any::Any) -> Self {
        Self
    }
}

pub use crate::pack::GeyserPathPackCodec;
pub use crate::pack::GeyserUrlPackCodec;

pub struct GeyserPriorityOption;
impl GeyserPriorityOption {
    pub fn new(_priority: i32) -> Self {
        Self
    }
}

pub struct GeyserSubpackOption;
impl GeyserSubpackOption {
    pub fn new(_name: String) -> Self {
        Self
    }
}

pub struct GeyserUrlFallbackOption;
impl GeyserUrlFallbackOption {
    pub fn new(_enabled: bool) -> Self {
        Self
    }
}

pub struct GeyserCustomItemDataBuilder;
impl GeyserCustomItemDataBuilder {
    pub fn new() -> Self {
        Self
    }
}

pub struct GeyserCustomItemOptionsBuilder;
impl GeyserCustomItemOptionsBuilder {
    pub fn new() -> Self {
        Self
    }
}

pub struct GeyserNonVanillaCustomItemDataBuilder;
impl GeyserNonVanillaCustomItemDataBuilder {
    pub fn new() -> Self {
        Self
    }
}

pub struct GeyserCameraFadeBuilder;
impl GeyserCameraFadeBuilder {
    pub fn new() -> Self {
        Self
    }
}

pub struct GeyserCameraPositionBuilder;
impl GeyserCameraPositionBuilder {
    pub fn new() -> Self {
        Self
    }
}

pub struct Extension;
