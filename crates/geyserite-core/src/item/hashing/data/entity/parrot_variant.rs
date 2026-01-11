//! Parrot variant types
//!
//! Ported from: org/geysermc/geyser/item/hashing/data/entity/ParrotVariant.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/hashing/data/entity/ParrotVariant.java

/// Parrot variant types (ordered and named by Java ID)
///
/// Ported from: org/geysermc/geyser/item/hashing/data/entity/ParrotVariant.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/hashing/data/entity/ParrotVariant.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum ParrotVariant {
    RedBlue = 0,
    Blue = 1,
    Green = 2,
    YellowBlue = 3,
    Gray = 4,
}
