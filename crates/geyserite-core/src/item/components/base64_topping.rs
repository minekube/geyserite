//! Base64 topping
//!
//! Ported from: org/geysermc/geyser/item/components/Base64Topping.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/components/Base64Topping.java

/// Base64 encoded topping data
///
/// Ported from: org/geysermc/geyser/item/components/Base64Topping.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/components/Base64Topping.java
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Base64Topping {
    pub data: String,
}

impl Base64Topping {
    pub fn new(data: String) -> Self {
        Self { data }
    }
}
