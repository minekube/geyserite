//! Custom block permutation
//!
//! Ported from: org/geysermc/geyser/api/block/custom/CustomBlockPermutation.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/block/custom/CustomBlockPermutation.java

// TODO: Port CustomBlockComponents and BoxComponent
/// Placeholder for CustomBlockComponents
#[derive(Debug, Clone)]
pub struct CustomBlockComponents;

/// Placeholder for BoxComponent
#[derive(Debug, Clone)]
pub struct BoxComponent;

/// Custom block permutation
///
/// Ported from: org/geysermc/geyser/api/block/custom/CustomBlockPermutation.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/block/custom/CustomBlockPermutation.java
#[derive(Debug, Clone)]
pub struct CustomBlockPermutation {
    pub components: CustomBlockComponents,
    pub condition: String,
}

impl CustomBlockPermutation {
    pub fn new(components: CustomBlockComponents, condition: String) -> Self {
        Self {
            components,
            condition,
        }
    }
}
