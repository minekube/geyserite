//! Ported from: org/geysermc/geyser/api/block/custom/NonVanillaCustomBlockData.java

use crate::block::custom::CustomBlockData;

/// A block that vanilla Java doesn't have, because it comes from a mod of the Java server
pub trait NonVanillaCustomBlockData: CustomBlockData {
    /// The namespace of the block, which is a part of its identifier: `namespace:name`
    fn namespace(&self) -> &str;
}
