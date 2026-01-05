//! Java Edition protocol implementation
//!
//! This crate implements the Java Edition protocol for connecting
//! to Java servers. The implementation is based on MCProtocolLib.
//!
//! Reference: https://github.com/GeyserMC/MCProtocolLib

pub mod client;
pub mod codec;
pub mod error;
pub mod packet;
pub mod state;

pub use client::JavaClient;
pub use error::JavaProtocolError;
pub use state::ProtocolState;
