//! Authentication module for Bedrock client login and Java server connection
//!
//! Ported from: org/geysermc/geyser/session/auth/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/session/auth
//!
//! This module handles:
//! - Parsing the JWT identity chain from LoginPacket
//! - Extracting player identity (XUID, username, UUID)
//! - Extracting client data (skin, device info)
//! - Xbox Live token validation (when online mode is enabled)
//! - Microsoft OAuth for Java server authentication

mod chain;
mod client_data;
pub mod microsoft;

pub use chain::{AuthChainData, AuthError, IdentityData, parse_login_chain, verify_jwt_chain};
pub use client_data::{
    ClientData, ClientDataError, DeviceOS, InputMode, UIProfile,
    SkinData, SkinAnimation, PersonaPiece, PieceTintColor, parse_client_data,
};
pub use microsoft::{
    MicrosoftAuth, MicrosoftAuthError, MinecraftAuthResult, DeviceCodeResponse,
    xsts_error_message, GEYSER_CLIENT_ID,
};
