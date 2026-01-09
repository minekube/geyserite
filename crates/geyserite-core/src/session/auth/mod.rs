//! Authentication and client data
//!
//! Ported from: org/geysermc/geyser/session/auth/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/session/auth

pub mod bedrock_client_data;

pub use bedrock_client_data::{BedrockClientData, DeviceOs, InputMode, UiProfile};
