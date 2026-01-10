//! Lifecycle events
//!
//! Ported from: org/geysermc/geyser/api/event/lifecycle/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/api/src/main/java/org/geysermc/geyser/api/event/lifecycle

pub mod define_commands;
pub mod define_custom_blocks;
pub mod define_custom_skulls;
pub mod initialize;
pub mod load_resource_packs;
pub mod register_permission_checkers;
pub mod register_permissions;
pub mod reload;
pub mod shutdown;

pub use define_commands::{GeyserDefineCommandsEvent, GeyserDefineCommandsEventImpl};
pub use define_custom_blocks::GeyserDefineCustomBlocksEvent;
pub use define_custom_skulls::{GeyserDefineCustomSkullsEvent, SkullTextureType};
pub use initialize::{GeyserPostInitializeEvent, GeyserPreInitializeEvent};
#[allow(deprecated)]
pub use load_resource_packs::GeyserLoadResourcePacksEvent;
pub use register_permission_checkers::{
    GeyserRegisterPermissionCheckersEvent, GeyserRegisterPermissionCheckersEventImpl,
};
pub use register_permissions::GeyserRegisterPermissionsEvent;
pub use reload::{GeyserPostReloadEvent, GeyserPreReloadEvent};
pub use shutdown::GeyserShutdownEvent;
