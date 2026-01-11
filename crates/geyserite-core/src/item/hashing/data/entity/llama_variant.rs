//! Llama variant types
//!
//! Ported from: org/geysermc/geyser/item/hashing/data/entity/LlamaVariant.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/hashing/data/entity/LlamaVariant.java

/// Llama variant types (ordered and named by Java ID)
///
/// Ported from: org/geysermc/geyser/item/hashing/data/entity/LlamaVariant.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/hashing/data/entity/LlamaVariant.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum LlamaVariant {
    Creamy = 0,
    White = 1,
    Brown = 2,
    Gray = 3,
}
