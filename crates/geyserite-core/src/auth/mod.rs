//! Authentication module for Bedrock client login
//!
//! Ported from: org/geysermc/geyser/session/auth/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/session/auth
//!
//! This module handles:
//! - Parsing the JWT identity chain from LoginPacket
//! - Extracting player identity (XUID, username, UUID)
//! - Extracting client data (skin, device info)
//! - Xbox Live token validation (when online mode is enabled)

mod chain;
mod client_data;

pub use chain::{AuthChainData, AuthError, IdentityData, parse_login_chain};
pub use client_data::{
    ClientData, ClientDataError, DeviceOS, InputMode, UIProfile,
    SkinData, SkinAnimation, PersonaPiece, PieceTintColor, parse_client_data,
};
