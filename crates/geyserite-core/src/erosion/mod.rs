//! Erosion packet handling system
//!
//! Ported from: org/geysermc/geyser/erosion/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/erosion
//!
//! Erosion is Geyser's system for communicating with the backend Java server
//! for block-related operations.

pub mod error;
pub mod geyserbound_handshake_packet_handler;
pub mod handler;
pub mod unix_socket_client_listener;

pub use error::ErosionCancellationError;
pub use geyserbound_handshake_packet_handler::{
    GeyserboundHandshakePacket, GeyserboundHandshakePacketHandler, TransportType,
};
pub use handler::{
    AbstractGeyserboundPacketHandler, BatchBlockIdPacket, BlockEntityPacket, BlockIdPacket,
    BlockLookupFailPacket, BlockPlacePacket, GeyserboundPacket, GeyserboundPacketHandler,
    PickBlockPacket, PistonEventPacket,
};
pub use unix_socket_client_listener::UnixSocketClientListener;
