//! Path-based pack codec for resource packs loaded from filesystem
//!
//! Ported from: org/geysermc/geyser/api/pack/PathPackCodec.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/pack/PathPackCodec.java

use super::PackCodec;
use std::path::Path;

/// Codec for resource packs loaded from a filesystem path
///
/// Ported from: org/geysermc/geyser/api/pack/PathPackCodec.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/pack/PathPackCodec.java
pub trait PathPackCodec: PackCodec {
    /// Get the filesystem path to the resource pack
    fn path(&self) -> &Path;
}
