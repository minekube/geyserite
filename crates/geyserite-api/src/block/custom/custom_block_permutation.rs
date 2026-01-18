//! Custom block permutation
//!
//! Ported from: org/geysermc/geyser/api/block/custom/CustomBlockPermutation.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/block/custom/CustomBlockPermutation.java

use crate::block::custom::component::CustomBlockComponents;

/// Custom block permutation
///
/// Contains custom block components mapped to a Molang query that should return true or false.
pub struct CustomBlockPermutation {
    pub components: Box<dyn CustomBlockComponents>,
    pub condition: String,
}

impl CustomBlockPermutation {
    pub fn new(components: Box<dyn CustomBlockComponents>, condition: String) -> Self {
        Self {
            components,
            condition,
        }
    }
}

impl Clone for CustomBlockPermutation {
    fn clone(&self) -> Self {
        Self {
            components: self.components.clone_box(),
            condition: self.condition.clone(),
        }
    }
}

impl std::fmt::Debug for CustomBlockPermutation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CustomBlockPermutation")
            .field("condition", &self.condition)
            .field("components", &"<dyn CustomBlockComponents>")
            .finish()
    }
}
