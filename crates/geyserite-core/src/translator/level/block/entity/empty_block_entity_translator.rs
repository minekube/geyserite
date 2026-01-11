//! Empty block entity translator
//!
//! Ported from: org/geysermc/geyser/translator/level/block/entity/EmptyBlockEntityTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/level/block/entity/EmptyBlockEntityTranslator.java

use super::BlockEntityTranslator;
use crate::level::block::r#type::BlockState;
use crate::session::GeyserSession;
use nbtx::Value as NbtValue;
use std::collections::HashMap;

/// Empty block entity translator that does nothing
///
/// Ported from: org/geysermc/geyser/translator/level/block/entity/EmptyBlockEntityTranslator.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/level/block/entity/EmptyBlockEntityTranslator.java
pub struct EmptyBlockEntityTranslator;

impl BlockEntityTranslator for EmptyBlockEntityTranslator {
    fn translate_tag(
        &self,
        _session: &GeyserSession,
        _bedrock_nbt: &mut HashMap<String, NbtValue>,
        _java_nbt: &HashMap<String, NbtValue>,
        _block_state: BlockState,
    ) {
        // No translation needed for empty block entities
    }
}
