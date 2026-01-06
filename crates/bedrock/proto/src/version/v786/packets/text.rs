//! TextPacket - re-exported from bedrock-protocol-rs
//!
//! This module re-exports the TextPacket from bedrock-protocol-rs.
//! The ProtoCodec implementation is provided by the proto-codec feature.

// Re-export the TextPacket and related types from bedrock-protocol-rs
pub use bedrock_protocol_rs::packet::{TextPacket, TextType, TextFormatType};
