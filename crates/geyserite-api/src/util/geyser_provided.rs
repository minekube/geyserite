//! Marker for API values supplied by Geyser.
//!
//! Ported from: org/geysermc/geyser/api/util/GeyserProvided.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/util/GeyserProvided.java

/// Marks a concrete implementation as supplied by Geyser.
///
/// Java carries this metadata as a runtime annotation and core validates it
/// before accepting selected API implementations. Rust has no runtime class
/// annotations; the equivalent ownership marker is a trait implemented by the
/// concrete API implementation. Core validation sites can bound against this
/// trait when they need the same guarantee.
pub trait GeyserProvided: Send + Sync {}
