//! Resource pack option implementations
//!
//! Ported from: org/geysermc/geyser/pack/option/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/pack/option

pub mod geyser_priority_option;
pub mod geyser_subpack_option;
pub mod geyser_url_fallback_option;
pub mod option_holder;

pub use geyser_priority_option::GeyserPriorityOption;
pub use geyser_subpack_option::GeyserSubpackOption;
pub use geyser_url_fallback_option::GeyserUrlFallbackOption;
pub use option_holder::OptionHolder;
