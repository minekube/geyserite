//! Erosion packet handling system
//!
//! Ported from: org/geysermc/geyser/erosion/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/erosion
//!
//! Erosion is Geyser's system for communicating with the backend Java server
//! for block-related operations.

pub mod error;
pub mod handler;

pub use error::ErosionCancellationError;
pub use handler::{
    AbstractGeyserboundPacketHandler, BatchBlockIdPacket, BlockEntityPacket, BlockIdPacket,
    BlockLookupFailPacket, BlockPlacePacket, GeyserboundPacket, GeyserboundPacketHandler,
    PickBlockPacket, PistonEventPacket,
};
