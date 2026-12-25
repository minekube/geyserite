//! What clients of Bedrock 26.0 get instead of newer content
//!
//! Ported from: org/geysermc/geyser/registry/populator/conversion/GoldenDandelionConverter.java
//!
//! Geyser dropped this version, so the file is no longer in its main branch.

use super::ConversionHelper;

pub(super) fn helper(parent: &'static ConversionHelper) -> ConversionHelper {
    let mut helper = ConversionHelper::with_parent(parent);
    helper.block_without_states("golden_dandelion", "dandelion");
    helper
}
