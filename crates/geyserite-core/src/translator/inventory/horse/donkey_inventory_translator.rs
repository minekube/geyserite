//! Donkey inventory translator
//!
//! Ported from: org/geysermc/geyser/translator/inventory/horse/DonkeyInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/horse/DonkeyInventoryTranslator.java

use super::abstract_horse_inventory_translator::AbstractHorseInventoryTranslator;

/// Donkey inventory translator
///
/// Ported from: org/geysermc/geyser/translator/inventory/horse/DonkeyInventoryTranslator.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/horse/DonkeyInventoryTranslator.java
pub struct DonkeyInventoryTranslator {
    translator: AbstractHorseInventoryTranslator,
}

impl DonkeyInventoryTranslator {
    pub fn new(size: usize) -> Self {
        Self {
            translator: AbstractHorseInventoryTranslator::new(size),
        }
    }
}
