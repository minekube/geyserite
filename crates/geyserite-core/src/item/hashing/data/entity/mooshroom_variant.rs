//! Mooshroom variant types
//!
//! Ported from: org/geysermc/geyser/item/hashing/data/entity/MooshroomVariant.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/hashing/data/entity/MooshroomVariant.java

/// Mooshroom variant types (ordered and named by Java ID)
///
/// Ported from: org/geysermc/geyser/item/hashing/data/entity/MooshroomVariant.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/hashing/data/entity/MooshroomVariant.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum MooshroomVariant {
    Red = 0,
    Brown = 1,
}
