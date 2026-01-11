//! Pizza topping
//!
//! Ported from: org/geysermc/geyser/item/components/Topping.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/components/Topping.java

use geyserite_api::Identifier;

/// Pizza topping
///
/// Ported from: org/geysermc/geyser/item/components/Topping.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/components/Topping.java
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Topping {
    pub item: Identifier,
}

impl Topping {
    pub fn new(item: Identifier) -> Self {
        Self { item }
    }
}
