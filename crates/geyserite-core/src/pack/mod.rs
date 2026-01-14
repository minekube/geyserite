//! Resource pack handling
//!
//! Ported from: org/geysermc/geyser/api/pack/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/api/src/main/java/org/geysermc/geyser/api/pack

pub mod codec;
pub mod geyser_resource_pack;
pub mod geyser_resource_pack_manifest;
pub mod manifest;
pub mod option;
pub mod resource_pack;

pub use codec::PackCodec;
pub use geyser_resource_pack::{GeyserResourcePack, GeyserResourcePackBuilder, CHUNK_SIZE};
pub use geyser_resource_pack_manifest::GeyserResourcePackManifest;
pub use manifest::{
    ManifestDependency, ManifestHeader, ManifestModule, ManifestSetting, ManifestSubpack,
    ManifestVersion, ResourcePackManifest,
};
pub use option::{GeyserPriorityOption, GeyserSubpackOption, GeyserUrlFallbackOption};
pub use resource_pack::{ResourcePack, ResourcePackBuilder};
