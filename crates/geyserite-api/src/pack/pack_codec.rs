//! Base pack codec trait for resource packs
//!
//! Ported from: org/geysermc/geyser/api/pack/PackCodec.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/pack/PackCodec.java

use std::io::{Read, Seek};

/// Combined trait for types that are both Read and Seek
pub trait ReadSeek: Read + Seek {}

/// Blanket implementation for all types that implement both Read and Seek
impl<T: Read + Seek> ReadSeek for T {}

/// Represents a pack codec that can be used to provide resource packs to clients
///
/// Ported from: org/geysermc/geyser/api/pack/PackCodec.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/pack/PackCodec.java
pub trait PackCodec: Send + Sync {
    /// Gets the SHA256 hash of the resource pack
    fn sha256(&self) -> Vec<u8>;

    /// Gets the resource pack file size in bytes
    fn size(&self) -> u64;

    /// Serializes the codec into a readable and seekable byte stream
    fn serialize(&self) -> std::io::Result<Box<dyn ReadSeek>>;

    /// Returns true if this is a URL-based codec
    fn is_url_codec(&self) -> bool {
        false
    }

    /// Returns the CDN URL for URL-backed packs. Local pack codecs intentionally return none.
    fn url(&self) -> Option<&str> {
        None
    }

    /// Try to downcast this to a PathPackCodec
    fn as_path_codec(&self) -> Option<&dyn super::PathPackCodec> {
        None
    }
}
