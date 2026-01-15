//! URL-based pack codec for resource packs loaded from remote URLs
//!
//! Ported from: org/geysermc/geyser/api/pack/UrlPackCodec.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/pack/UrlPackCodec.java

use super::PackCodec;

/// Codec for resource packs loaded from a remote URL
///
/// Important requirements for Bedrock clients:
/// - URL must be a direct download link to a .zip or .mcpack file
/// - Server must return `application/zip` Content-Type header
/// - Server must set correct Content-Length header
///
/// Ported from: org/geysermc/geyser/api/pack/UrlPackCodec.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/pack/UrlPackCodec.java
pub trait UrlPackCodec: PackCodec + Send + Sync {
    /// Get the URL to download the resource pack from
    fn url(&self) -> &str;
}
