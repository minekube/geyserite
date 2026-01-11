//! Hanging sign block entity translator
//!
//! Ported from: org/geysermc/geyser/translator/level/block/entity/HangingSignBlockEntityTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/level/block/entity/HangingSignBlockEntityTranslator.java

use super::sign_block_entity_translator::SignBlockEntityTranslator;

/// Hanging sign block entity translator
///
/// Ported from: org/geysermc/geyser/translator/level/block/entity/HangingSignBlockEntityTranslator.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/level/block/entity/HangingSignBlockEntityTranslator.java
pub struct HangingSignBlockEntityTranslator {
    sign: SignBlockEntityTranslator,
}

impl HangingSignBlockEntityTranslator {
    pub fn new() -> Self {
        Self {
            sign: SignBlockEntityTranslator::new(),
        }
    }
}
