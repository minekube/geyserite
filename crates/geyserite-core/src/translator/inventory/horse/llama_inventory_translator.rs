//! Llama inventory translator
//!
//! Ported from: org/geysermc/geyser/translator/inventory/horse/LlamaInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/horse/LlamaInventoryTranslator.java

use super::abstract_horse_inventory_translator::AbstractHorseInventoryTranslator;

/// Llama inventory translator
///
/// Ported from: org/geysermc/geyser/translator/inventory/horse/LlamaInventoryTranslator.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/horse/LlamaInventoryTranslator.java
pub struct LlamaInventoryTranslator {
    translator: AbstractHorseInventoryTranslator,
}

impl LlamaInventoryTranslator {
    pub fn new(size: usize) -> Self {
        Self {
            translator: AbstractHorseInventoryTranslator::new(size),
        }
    }
}
