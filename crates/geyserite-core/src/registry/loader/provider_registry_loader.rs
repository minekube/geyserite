//! Provider registry loader
//!
//! Ported from: org/geysermc/geyser/registry/loader/ProviderRegistryLoader.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/loader/ProviderRegistryLoader.java

use crate::registry::provider::ProviderSupplier;
use std::any::TypeId;
use std::collections::HashMap;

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
        mut providers: HashMap<TypeId, ProviderSupplier>,
    ) -> HashMap<TypeId, ProviderSupplier> {
        // misc
        providers.insert(
            TypeId::of::<IdentifierBuilder>(),
            Box::new(|args| {
                Box::new(IdentifierImpl::of(
                    args[0].downcast_ref::<String>().unwrap(),
                    args[1].downcast_ref::<String>().unwrap(),
                ))
            }),
        );

        // commands
        providers.insert(
            TypeId::of::<CommandBuilder>(),
            Box::new(|args| {
                Box::new(GeyserExtensionCommandBuilder::new(
                    args[0].downcast_ref::<Extension>().unwrap(),
                ))
            }),
        );

        // custom blocks
        providers.insert(
            TypeId::of::<CustomBlockComponentsBuilder>(),
            Box::new(|_| Box::new(GeyserCustomBlockComponentsBuilder::new())),
        );
        providers.insert(
            TypeId::of::<CustomBlockDataBuilder>(),
            Box::new(|_| Box::new(GeyserCustomBlockDataBuilder::new())),
        );
        providers.insert(
            TypeId::of::<JavaBlockStateBuilder>(),
            Box::new(|_| Box::new(GeyserJavaBlockStateBuilder::new())),
        );
        providers.insert(
            TypeId::of::<NonVanillaCustomBlockDataBuilder>(),
            Box::new(|_| Box::new(GeyserNonVanillaCustomBlockDataBuilder::new())),
        );
        providers.insert(
            TypeId::of::<MaterialInstanceBuilder>(),
            Box::new(|_| Box::new(GeyserMaterialInstanceBuilder::new())),
        );
        providers.insert(
            TypeId::of::<GeometryComponentBuilder>(),
            Box::new(|_| Box::new(GeyserGeometryComponentBuilder::new())),
        );

        // misc
        providers.insert(
            TypeId::of::<EventRegistrar>(),
            Box::new(|args| Box::new(GeyserEventRegistrar::new(args[0].downcast_ref().unwrap()))),
        );

        // packs
        providers.insert(
            TypeId::of::<PathPackCodecBuilder>(),
            Box::new(|args| {
                Box::new(GeyserPathPackCodec::new(
                    args[0].downcast_ref::<std::path::PathBuf>().unwrap().clone(),
                ))
            }),
        );
        providers.insert(
            TypeId::of::<UrlPackCodecBuilder>(),
            Box::new(|args| {
                Box::new(GeyserUrlPackCodec::new(
                    args[0].downcast_ref::<String>().unwrap().clone(),
                ))
            }),
        );
        providers.insert(
            TypeId::of::<PriorityOptionBuilder>(),
            Box::new(|args| {
                Box::new(GeyserPriorityOption::new(
                    *args[0].downcast_ref::<i32>().unwrap(),
                ))
            }),
        );
        providers.insert(
            TypeId::of::<SubpackOptionBuilder>(),
            Box::new(|args| {
                Box::new(GeyserSubpackOption::new(
                    args[0].downcast_ref::<String>().unwrap().clone(),
                ))
            }),
        );
        providers.insert(
            TypeId::of::<UrlFallbackOptionBuilder>(),
            Box::new(|args| {
                Box::new(GeyserUrlFallbackOption::new(
                    *args[0].downcast_ref::<bool>().unwrap(),
                ))
            }),
        );

        // items
        providers.insert(
            TypeId::of::<CustomItemDataBuilder>(),
            Box::new(|_| Box::new(GeyserCustomItemDataBuilder::new())),
        );
        providers.insert(
            TypeId::of::<CustomItemOptionsBuilder>(),
            Box::new(|_| Box::new(GeyserCustomItemOptionsBuilder::new())),
        );
        providers.insert(
            TypeId::of::<NonVanillaCustomItemDataBuilder>(),
            Box::new(|_| Box::new(GeyserNonVanillaCustomItemDataBuilder::new())),
        );

        // cameras
        providers.insert(
            TypeId::of::<CameraFadeBuilder>(),
            Box::new(|_| Box::new(GeyserCameraFadeBuilder::new())),
        );
        providers.insert(
            TypeId::of::<CameraPositionBuilder>(),
            Box::new(|_| Box::new(GeyserCameraPositionBuilder::new())),
        );

        providers
    }
}

// Placeholder type markers for the registry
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

// Placeholder implementations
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
