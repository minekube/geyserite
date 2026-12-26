//! Custom blocks that vanilla Java doesn't have. They only differ by their namespace.
//!
//! Ported from: org/geysermc/geyser/level/block/GeyserNonVanillaCustomBlockData.java

use geyserite_api::block::custom::nonvanilla::NonVanillaCustomBlockData;

use super::{GeyserCustomBlockData, GeyserCustomBlockDataBuilder};

impl GeyserCustomBlockData {
    /// A block that is called `namespace:name`, for one that a mod adds to the Java server
    pub fn non_vanilla_builder(namespace: impl Into<String>) -> GeyserCustomBlockDataBuilder {
        let mut builder = Self::builder();
        builder.namespace = Some(namespace.into());
        builder
    }
}

impl NonVanillaCustomBlockData for GeyserCustomBlockData {
    fn namespace(&self) -> &str {
        self.identifier().split_once(':').map_or("", |(namespace, _)| namespace)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use geyserite_api::block::custom::CustomBlockData;

    #[test]
    fn their_identifier_has_the_namespace_of_the_mod() {
        let ore = GeyserCustomBlockData::non_vanilla_builder("mymod").name("ore".to_string());
        let ore = ore.boolean_property("lit".to_string()).build().unwrap();
        assert_eq!(ore.identifier(), "mymod:ore");
        assert_eq!(ore.as_non_vanilla().map(NonVanillaCustomBlockData::namespace), Some("mymod"));
        // States know the block with its namespace
        let state = ore.block_state_builder().boolean_property("lit".to_string(), true);
        assert_eq!(state.build().unwrap().block().identifier(), "mymod:ore");

        let block = GeyserCustomBlockData::builder().name("ore".to_string()).build().unwrap();
        assert_eq!(block.identifier(), "geyser_custom:ore");
        assert!(block.as_non_vanilla().is_none());
    }
}
