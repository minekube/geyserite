//! Custom block permutation
//!
//! Ported from: org/geysermc/geyser/api/block/custom/CustomBlockPermutation.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/block/custom/CustomBlockPermutation.java

use crate::block::custom::component::CustomBlockComponents;

/// Custom block permutation
///
/// Represents a conditional state of a custom block with specific components.
#[derive(Debug, Clone)]
pub struct CustomBlockPermutation<T: CustomBlockComponents> {
    pub components: T,
    pub condition: String,
}

impl<T: CustomBlockComponents> CustomBlockPermutation<T> {
    pub fn new(components: T, condition: String) -> Self {
        Self {
            components,
            condition,
        }
    }
}
