//! Fox variant types
//!
//! Ported from: org/geysermc/geyser/item/hashing/data/entity/FoxVariant.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/hashing/data/entity/FoxVariant.java

/// Fox variant types (ordered and named by Java ID)
///
/// Ported from: org/geysermc/geyser/item/hashing/data/entity/FoxVariant.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/hashing/data/entity/FoxVariant.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum FoxVariant {
    Red = 0,
    Snow = 1,
}
