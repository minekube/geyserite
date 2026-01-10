//! Entity types and traits
//!
//! Ported from: org/geysermc/geyser/api/entity/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/api/src/main/java/org/geysermc/geyser/api/entity

pub mod property;

pub use property::{
    GeyserBooleanEntityProperty, GeyserEntityProperty, GeyserEnumEntityProperty,
    GeyserFloatEntityProperty, GeyserIntEntityProperty, GeyserStringEnumProperty,
};
