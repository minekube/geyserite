//! Block property types
//!
//! Ported from: org/geysermc/geyser/level/block/property/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/level/block/property

pub mod basic_enum;

pub use basic_enum::{BasicEnumProperty, ChestType, FrontAndTop, common as common_properties};
