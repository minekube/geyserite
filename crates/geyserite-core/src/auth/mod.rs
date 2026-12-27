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
mod full_token;
pub mod microsoft;
pub mod saved_auth_chains;
pub mod session_service;
mod validity;

pub use chain::{
    create_encryption_handshake, parse_auth_chain, parse_auth_payload, parse_login_chain, validate_self_signed_token,
    verify_client_data_jwt, verify_jwt_chain, AuthChainData, AuthError, AuthPayloadKind, IdentityData,
};
pub(crate) use chain::{name_uuid_from_bytes, offline_uuid};
pub use client_data::{
    parse_client_data, ClientData, ClientDataError, DeviceOS, InputMode, PersonaPiece, PieceTintColor, SkinAnimation,
    SkinData, UIProfile,
};
pub(crate) use full_token::prefetch_full_token_keys;
pub use full_token::{validate_full_token, FullTokenValidator, HttpJsonFetcher, TokenValidationError};
pub use microsoft::{
    // Functions
    authenticate_device_code,
    xsts_error_message,
    // Traits
    Expirable,
    // High-level auth manager
    JavaAuthManager,
    // Core types
    MicrosoftAuthClient,
    MicrosoftAuthError,
    MinecraftProfile,
    MinecraftToken,
    MsaApplicationConfig,
    MsaDeviceCode,
    // Token types
    MsaToken,
    SavedLoginError,
    XblDeviceToken,
    XblUserToken,
    XblXstsToken,
    // Constants
    GEYSER_CLIENT_ID,
    SCOPE_NO_OFFLINE_ACCESS,
    SCOPE_OFFLINE_ACCESS,
};
pub use session_service::{JavaAccount, SessionService};
