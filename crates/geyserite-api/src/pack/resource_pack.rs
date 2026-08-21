//! Resource pack trait
//!
//! Ported from: org/geysermc/geyser/api/pack/ResourcePack.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/pack/ResourcePack.java

use std::any::Any;

use super::{PackCodec, ResourcePackManifestVersion};
use uuid::Uuid;

/// Represents a resource pack manifest
///
/// Trait definition - implementations are in geyserite-core
///
/// Ported from: org/geysermc/geyser/api/pack/ResourcePackManifest.java
pub trait ResourcePackManifest {
    /// Get the manifest header
    fn header(&self) -> &dyn ResourcePackHeader;

    /// Check if this manifest has a subpack with the given name
    ///
    /// Returns true if a subpack with the specified name exists in this manifest
    fn has_subpack(&self, name: &str) -> bool;
}

/// Resource pack manifest header
pub trait ResourcePackHeader {
    /// Get the pack UUID
    fn uuid(&self) -> Uuid;

    /// Get the pack version
    fn version(&self) -> &ResourcePackManifestVersion;
}

/// Represents a resource pack sent to Bedrock clients
///
/// This representation of a resource pack only contains what
/// Geyser requires to send it to the client.
///
/// Ported from: org/geysermc/geyser/api/pack/ResourcePack.java
pub trait ResourcePack: Any + Send + Sync {
    /// The PackCodec for this pack
    fn codec(&self) -> &dyn PackCodec;

    /// Gets the resource pack manifest
    fn manifest(&self) -> &dyn ResourcePackManifest;

    /// Gets the content key of the resource pack.
    /// Lack of a content key is represented by an empty String.
    fn content_key(&self) -> &str;

    /// Enables core event implementations to reject foreign resource-pack implementations,
    /// matching Java's `instanceof GeyserResourcePack` guard.
    fn as_any(&self) -> &dyn Any;

    /// Shortcut for getting the UUID from the ResourcePackManifest
    fn uuid(&self) -> Uuid {
        self.manifest().header().uuid()
    }
}

/// A builder for a resource pack
///
/// It allows providing a content key manually.
pub trait ResourcePackBuilder {
    /// Get the ResourcePackManifest of this resource pack
    fn manifest(&self) -> &dyn ResourcePackManifest;

    /// Get the PackCodec of this resource pack
    fn codec(&self) -> &dyn PackCodec;

    /// Get the current content key, or an empty string if not set
    fn content_key(&self) -> &str;

    /// Sets a content key for this resource pack
    fn set_content_key(&mut self, content_key: String);

    /// Build the resource pack
    fn build(self) -> Box<dyn ResourcePack>;
}
