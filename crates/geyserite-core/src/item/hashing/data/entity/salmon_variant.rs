//! Salmon variant types
//!
//! Ported from: org/geysermc/geyser/item/hashing/data/entity/SalmonVariant.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/hashing/data/entity/SalmonVariant.java

/// Salmon variant types (ordered and named by Java ID)
///
/// Ported from: org/geysermc/geyser/item/hashing/data/entity/SalmonVariant.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/hashing/data/entity/SalmonVariant.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum SalmonVariant {
    Small = 0,
    Medium = 1,
    Large = 2,
}
