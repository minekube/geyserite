//! Microsoft OAuth authentication for Minecraft Java Edition
//!
//! Ported from: net/raphimc/minecraftauth/
//! Link: https://github.com/RaphiMC/MinecraftAuth
//!
//! This module ports the MinecraftAuth library architecture:
//! - Expirable trait for tokens with expiry
//! - Holder<T> for lazy token refresh
//! - MSA, XBL, XSTS, and Minecraft token types
//! - JavaAuthManager for coordinated token management
//!
//! Flow (for non-title client IDs like Geyser's):
//! 1. MSA OAuth device code → MsaToken
//! 2. XBL User authenticate → XblUserToken
//! 3. XSTS authorize → XblXstsToken
//! 4. Minecraft launcher login → MinecraftToken
//! 5. Minecraft profile → MinecraftProfile

use parking_lot::Mutex;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use thiserror::Error;
use uuid::Uuid;

// =============================================================================
// Constants - Ported from MsaConstants.java and XblConstants.java
// =============================================================================

/// Geyser's registered Microsoft Azure application client ID
/// From: GeyserImpl.OAUTH_CONFIG
pub const GEYSER_CLIENT_ID: &str = "204cefd1-4818-4de1-b98d-513fae875d88";

/// Microsoft OAuth tenant for consumer accounts
pub const MS_TENANT: &str = "consumers";

/// Scope for Xbox Live authentication with offline access
/// From: MsaConstants.SCOPE_OFFLINE_ACCESS
pub const SCOPE_OFFLINE_ACCESS: &str = "XboxLive.signin XboxLive.offline_access";

/// Scope without offline access
/// From: MsaConstants.SCOPE_NO_OFFLINE_ACCESS
pub const SCOPE_NO_OFFLINE_ACCESS: &str = "XboxLive.signin";

/// XBL authentication relying party
/// From: XblConstants.XBL_AUTH_RELYING_PARTY
pub const XBL_AUTH_RELYING_PARTY: &str = "http://auth.xboxlive.com";

/// Java XSTS relying party
/// From: XblConstants.JAVA_XSTS_RELYING_PARTY
pub const JAVA_XSTS_RELYING_PARTY: &str = "rp://api.minecraftservices.com/";

// =============================================================================
// Errors
// =============================================================================

/// Microsoft authentication errors
#[derive(Debug, Error)]
pub enum MicrosoftAuthError {
    #[error("HTTP request failed: {0}")]
    Http(#[from] reqwest::Error),

    #[error("JSON parsing failed: {0}")]
    Json(#[from] serde_json::Error),

    #[error("Device code expired")]
    DeviceCodeExpired,

    #[error("Authorization declined by user")]
    AuthorizationDeclined,

    #[error("Bad verification code")]
    BadVerificationCode,

    #[error("Authorization pending (user hasn't completed login)")]
    AuthorizationPending,

    #[error("Xbox Live authentication failed: {0}")]
    XboxLiveFailed(String),

    #[error("XSTS authentication failed: error code {0}")]
    XstsFailed(u64),

    #[error("Minecraft authentication failed: {0}")]
    MinecraftAuthFailed(String),

    #[error("Player does not own Minecraft")]
    NoMinecraftOwnership,

    #[error("Player has no Minecraft profile")]
    NoMinecraftProfile,

    #[error("Authentication cancelled")]
    Cancelled,

    #[error("Timeout waiting for user authentication")]
    Timeout,

    #[error("Token expired and no refresh token available")]
    NoRefreshToken,

    #[error("IO error: {0}")]
    Io(String),
}

// =============================================================================
// Expirable trait - Ported from util/Expirable.java
// =============================================================================

/// Trait for tokens that can expire
/// Ported from: net/raphimc/minecraftauth/util/Expirable.java
pub trait Expirable {
    /// Get the expiry time in milliseconds since UNIX epoch
    fn expire_time_ms(&self) -> i64;

    /// Check if this token is expired
    fn is_expired(&self) -> bool {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64;
        self.expire_time_ms() <= now
    }
}

// =============================================================================
// Holder<T> - Ported from util/holder/Holder.java
// =============================================================================

/// A thread-safe holder for an expirable value that can be refreshed as needed.
/// Ported from: net/raphimc/minecraftauth/util/holder/Holder.java
pub struct Holder<T: Expirable + Clone> {
    value: Mutex<Option<T>>,
    refresh_fn: Box<dyn Fn() -> Result<T, MicrosoftAuthError> + Send + Sync>,
}

impl<T: Expirable + Clone> Holder<T> {
    /// Create a new holder with a refresh function
    pub fn new<F>(refresh_fn: F) -> Self
    where
        F: Fn() -> Result<T, MicrosoftAuthError> + Send + Sync + 'static,
    {
        Self {
            value: Mutex::new(None),
            refresh_fn: Box::new(refresh_fn),
        }
    }

    /// Returns the currently cached value without validation or refresh
    pub fn get_cached(&self) -> Option<T> {
        self.value.lock().clone()
    }

    /// Checks if the holder currently has a non-null value
    pub fn has_value(&self) -> bool {
        self.value.lock().is_some()
    }

    /// Checks if the currently cached value is None or expired
    pub fn is_expired(&self) -> bool {
        match &*self.value.lock() {
            None => true,
            Some(v) => v.is_expired(),
        }
    }

    /// Returns the up-to-date value, refreshing if necessary
    pub fn get_up_to_date(&self) -> Result<T, MicrosoftAuthError> {
        self.refresh_if_expired()?;
        self.get_cached()
            .ok_or_else(|| MicrosoftAuthError::Io("No value after refresh".to_string()))
    }

    /// Refreshes the value if it is None or expired
    pub fn refresh_if_expired(&self) -> Result<bool, MicrosoftAuthError> {
        if self.is_expired() {
            self.refresh()?;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    /// Forces a refresh of the value
    pub fn refresh(&self) -> Result<T, MicrosoftAuthError> {
        let new_value = (self.refresh_fn)()?;
        *self.value.lock() = Some(new_value.clone());
        Ok(new_value)
    }

    /// Set the value directly (for initialization)
    pub fn set(&self, value: T) {
        *self.value.lock() = Some(value);
    }
}

// =============================================================================
// MSA Types - Ported from msa/model/
// =============================================================================

/// MSA application configuration
/// Ported from: net/raphimc/minecraftauth/msa/model/MsaApplicationConfig.java
#[derive(Debug, Clone)]
pub struct MsaApplicationConfig {
    pub client_id: String,
    pub scope: String,
    pub client_secret: Option<String>,
    pub redirect_uri: Option<String>,
}

impl MsaApplicationConfig {
    pub fn new(client_id: impl Into<String>, scope: impl Into<String>) -> Self {
        Self {
            client_id: client_id.into(),
            scope: scope.into(),
            client_secret: None,
            redirect_uri: None,
        }
    }

    /// Returns true if this is a "title" client ID (hex format, not UUID)
    /// Title client IDs use SISU authentication flow
    pub fn is_title_client_id(&self) -> bool {
        // Title client IDs are hex strings like "00000000402b5328"
        // Regular client IDs are UUIDs like "204cefd1-4818-4de1-b98d-513fae875d88"
        !self.client_id.contains('-')
    }

    pub fn with_scope(&self, scope: impl Into<String>) -> Self {
        Self {
            client_id: self.client_id.clone(),
            scope: scope.into(),
            client_secret: self.client_secret.clone(),
            redirect_uri: self.redirect_uri.clone(),
        }
    }
}

/// MSA token
/// Ported from: net/raphimc/minecraftauth/msa/model/MsaToken.java
#[derive(Clone, Serialize, Deserialize)]
pub struct MsaToken {
    pub expire_time_ms: i64,
    pub access_token: String,
    pub refresh_token: Option<String>,
}

impl Expirable for MsaToken {
    fn expire_time_ms(&self) -> i64 {
        self.expire_time_ms
    }
}

/// MSA device code for user authentication
/// Ported from: net/raphimc/minecraftauth/msa/model/MsaDeviceCode.java
#[derive(Debug, Clone, Deserialize)]
pub struct MsaDeviceCode {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    pub expires_in: u32,
    pub interval: u32,
    pub message: String,
}

// =============================================================================
// XBL Types - Ported from xbl/model/
// =============================================================================

/// XBL User Token
/// Ported from: net/raphimc/minecraftauth/xbl/model/XblUserToken.java
#[derive(Clone, Serialize, Deserialize)]
pub struct XblUserToken {
    pub expire_time_ms: i64,
    pub token: String,
    pub user_hash: String,
}

impl Expirable for XblUserToken {
    fn expire_time_ms(&self) -> i64 {
        self.expire_time_ms
    }
}

/// XBL XSTS Token
/// Ported from: net/raphimc/minecraftauth/xbl/model/XblXstsToken.java
#[derive(Clone, Serialize, Deserialize)]
pub struct XblXstsToken {
    pub expire_time_ms: i64,
    pub token: String,
    pub user_hash: String,
}

impl Expirable for XblXstsToken {
    fn expire_time_ms(&self) -> i64 {
        self.expire_time_ms
    }
}

impl XblXstsToken {
    /// Get the authorization header value
    /// Ported from: XblXstsToken.getAuthorizationHeader()
    pub fn authorization_header(&self) -> String {
        format!("XBL3.0 x={};{}", self.user_hash, self.token)
    }
}

/// XBL Device Token (optional, for enhanced auth)
/// Ported from: net/raphimc/minecraftauth/xbl/model/XblDeviceToken.java
#[derive(Clone, Serialize, Deserialize)]
pub struct XblDeviceToken {
    pub expire_time_ms: i64,
    pub token: String,
    pub device_id: String,
}

impl Expirable for XblDeviceToken {
    fn expire_time_ms(&self) -> i64 {
        self.expire_time_ms
    }
}

// =============================================================================
// Minecraft Types - Ported from java/model/
// =============================================================================

/// Minecraft Token
/// Ported from: net/raphimc/minecraftauth/java/model/MinecraftToken.java
#[derive(Clone, Serialize, Deserialize)]
pub struct MinecraftToken {
    pub expire_time_ms: i64,
    #[serde(rename = "type")]
    pub token_type: String,
    pub token: String,
}

impl Expirable for MinecraftToken {
    fn expire_time_ms(&self) -> i64 {
        self.expire_time_ms
    }
}

impl MinecraftToken {
    /// Get the authorization header value
    /// Ported from: MinecraftToken.getAuthorizationHeader()
    pub fn authorization_header(&self) -> String {
        format!("{} {}", self.token_type, self.token)
    }
}

/// Minecraft Profile
/// Ported from: net/raphimc/minecraftauth/java/model/MinecraftProfile.java
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MinecraftProfile {
    pub id: Uuid,
    pub name: String,
}

impl Expirable for MinecraftProfile {
    fn expire_time_ms(&self) -> i64 {
        // Profile never expires
        i64::MAX
    }
}

// =============================================================================
// API Response Types
// =============================================================================

/// Error response from Microsoft token endpoint
#[derive(Debug, Clone, Deserialize)]
struct MsaErrorResponse {
    error: String,
    #[serde(default)]
    error_description: Option<String>,
}

/// XBL API response
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct XblApiResponse {
    not_after: String,
    token: String,
    display_claims: XblDisplayClaims,
}

#[derive(Debug, Clone, Deserialize)]
struct XblDisplayClaims {
    xui: Vec<XblUserInfo>,
}

#[derive(Debug, Clone, Deserialize)]
struct XblUserInfo {
    uhs: String,
}

/// XSTS error response
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct XstsErrorResponse {
    #[serde(rename = "XErr")]
    x_err: u64,
    #[expect(dead_code, reason = "whoever debugs it sees it")]
    message: String,
}

/// Minecraft auth API response
#[derive(Debug, Clone, Deserialize)]
struct MinecraftAuthApiResponse {
    access_token: String,
    token_type: String,
    expires_in: u32,
}

/// Minecraft profile API response (raw from API)
#[derive(Debug, Clone, Deserialize)]
struct MinecraftProfileApiResponse {
    id: String,
    name: String,
}

// =============================================================================
// Request Types - Ported from request classes
// =============================================================================

/// XBL User Authenticate request body
/// Ported from: net/raphimc/minecraftauth/xbl/request/XblUserAuthenticateRequest.java
#[derive(Debug, Serialize)]
#[serde(rename_all = "PascalCase")]
struct XblUserAuthRequest {
    properties: XblUserAuthProperties,
    relying_party: String,
    token_type: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "PascalCase")]
struct XblUserAuthProperties {
    auth_method: String,
    site_name: String,
    rps_ticket: String,
}

/// XSTS Authorize request body
/// Ported from: net/raphimc/minecraftauth/xbl/request/XblXstsAuthorizeRequest.java
#[derive(Debug, Serialize)]
#[serde(rename_all = "PascalCase")]
struct XstsAuthRequest {
    properties: XstsAuthProperties,
    relying_party: String,
    token_type: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "PascalCase")]
struct XstsAuthProperties {
    sandbox_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    device_token: Option<String>,
    user_tokens: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    title_token: Option<String>,
}

/// Minecraft Launcher Login request body
/// Ported from: net/raphimc/minecraftauth/java/request/MinecraftLauncherLoginRequest.java
#[derive(Debug, Serialize)]
struct MinecraftLauncherLoginRequest {
    platform: String,
    xtoken: String,
}

// =============================================================================
// HTTP Client - Authentication requests
// =============================================================================

/// Microsoft authentication HTTP client
pub struct MicrosoftAuthClient {
    client: Client,
    app_config: MsaApplicationConfig,
}

impl std::fmt::Debug for MicrosoftAuthClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MicrosoftAuthClient")
            .field("app_config", &self.app_config)
            .finish_non_exhaustive()
    }
}

impl MicrosoftAuthClient {
    /// Create a new client with the given application config
    pub fn new(app_config: MsaApplicationConfig) -> Self {
        let client = Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .expect("Failed to create HTTP client");
        Self { client, app_config }
    }

    /// Create a new client with Geyser's default config
    pub fn geyser() -> Self {
        Self::new(MsaApplicationConfig::new(
            GEYSER_CLIENT_ID,
            SCOPE_OFFLINE_ACCESS,
        ))
    }

    fn device_code_url(&self) -> String {
        format!(
            "https://login.microsoftonline.com/{MS_TENANT}/oauth2/v2.0/devicecode"
        )
    }

    fn token_url(&self) -> String {
        format!(
            "https://login.microsoftonline.com/{MS_TENANT}/oauth2/v2.0/token"
        )
    }

    /// Request device code for user authentication
    /// Ported from: DeviceCodeMsaAuthService
    pub async fn request_device_code(&self) -> Result<MsaDeviceCode, MicrosoftAuthError> {
        let response = self
            .client
            .post(self.device_code_url())
            .form(&[
                ("client_id", &self.app_config.client_id),
                ("scope", &self.app_config.scope),
            ])
            .send()
            .await?;

        if !response.status().is_success() {
            let error: MsaErrorResponse = response.json().await?;
            return Err(MicrosoftAuthError::XboxLiveFailed(format!(
                "{}: {}",
                error.error,
                error.error_description.unwrap_or_default()
            )));
        }

        Ok(response.json().await?)
    }

    /// Poll for Microsoft access token
    pub async fn poll_for_token(
        &self,
        device_code: &str,
    ) -> Result<MsaToken, MicrosoftAuthError> {
        let response = self
            .client
            .post(self.token_url())
            .form(&[
                ("client_id", &self.app_config.client_id),
                (
                    "grant_type",
                    &"urn:ietf:params:oauth:grant-type:device_code".to_string(),
                ),
                ("device_code", &device_code.to_string()),
            ])
            .send()
            .await?;

        if !response.status().is_success() {
            let error: MsaErrorResponse = response.json().await?;
            return match error.error.as_str() {
                "authorization_pending" => Err(MicrosoftAuthError::AuthorizationPending),
                "authorization_declined" => Err(MicrosoftAuthError::AuthorizationDeclined),
                "bad_verification_code" => Err(MicrosoftAuthError::BadVerificationCode),
                "expired_token" => Err(MicrosoftAuthError::DeviceCodeExpired),
                _ => Err(MicrosoftAuthError::XboxLiveFailed(format!(
                    "{}: {}",
                    error.error,
                    error.error_description.unwrap_or_default()
                ))),
            };
        }

        #[derive(Deserialize)]
        struct TokenResponse {
            access_token: String,
            expires_in: u32,
            refresh_token: Option<String>,
        }

        let resp: TokenResponse = response.json().await?;
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64;

        Ok(MsaToken {
            expire_time_ms: now_ms + (resp.expires_in as i64 * 1000),
            access_token: resp.access_token,
            refresh_token: resp.refresh_token,
        })
    }

    /// Refresh an MSA token
    /// Ported from: MsaRefreshTokenRequest
    pub async fn refresh_msa_token(
        &self,
        msa_token: &MsaToken,
    ) -> Result<MsaToken, MicrosoftAuthError> {
        let refresh_token = msa_token
            .refresh_token
            .as_ref()
            .ok_or(MicrosoftAuthError::NoRefreshToken)?;

        let response = self
            .client
            .post(self.token_url())
            .form(&[
                ("client_id", &self.app_config.client_id),
                ("grant_type", &"refresh_token".to_string()),
                ("refresh_token", refresh_token),
                ("scope", &self.app_config.scope),
            ])
            .send()
            .await?;

        if !response.status().is_success() {
            let error: MsaErrorResponse = response.json().await?;
            return Err(MicrosoftAuthError::XboxLiveFailed(format!(
                "{}: {}",
                error.error,
                error.error_description.unwrap_or_default()
            )));
        }

        #[derive(Deserialize)]
        struct TokenResponse {
            access_token: String,
            expires_in: u32,
            refresh_token: Option<String>,
        }

        let resp: TokenResponse = response.json().await?;
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64;

        Ok(MsaToken {
            expire_time_ms: now_ms + (resp.expires_in as i64 * 1000),
            access_token: resp.access_token,
            refresh_token: resp.refresh_token,
        })
    }

    /// Authenticate with Xbox Live
    /// Ported from: net/raphimc/minecraftauth/xbl/request/XblUserAuthenticateRequest.java
    pub async fn authenticate_xbl_user(
        &self,
        msa_token: &MsaToken,
    ) -> Result<XblUserToken, MicrosoftAuthError> {
        // For non-title client IDs (like Geyser's UUID-format ID), use "d=" prefix
        // For title client IDs (hex format), use "t=" prefix
        let rps_ticket = if self.app_config.is_title_client_id() {
            format!("t={}", msa_token.access_token)
        } else {
            format!("d={}", msa_token.access_token)
        };

        let request = XblUserAuthRequest {
            properties: XblUserAuthProperties {
                auth_method: "RPS".to_string(),
                site_name: "user.auth.xboxlive.com".to_string(),
                rps_ticket,
            },
            relying_party: XBL_AUTH_RELYING_PARTY.to_string(),
            token_type: "JWT".to_string(),
        };

        let response = self
            .client
            .post("https://user.auth.xboxlive.com/user/authenticate")
            .header("Content-Type", "application/json")
            .header("Accept", "application/json")
            .header("x-xbl-contract-version", "1")
            .json(&request)
            .send()
            .await?;

        if !response.status().is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(MicrosoftAuthError::XboxLiveFailed(body));
        }

        let api_response: XblApiResponse = response.json().await?;
        let user_hash = api_response
            .display_claims
            .xui
            .first()
            .map(|x| x.uhs.clone())
            .ok_or_else(|| MicrosoftAuthError::XboxLiveFailed("No user hash".to_string()))?;

        // Parse NotAfter timestamp
        let expire_time_ms = chrono::DateTime::parse_from_rfc3339(&api_response.not_after)
            .map(|dt| dt.timestamp_millis())
            .unwrap_or(i64::MAX);

        Ok(XblUserToken {
            expire_time_ms,
            token: api_response.token,
            user_hash,
        })
    }

    /// Authorize XSTS token
    /// Ported from: net/raphimc/minecraftauth/xbl/request/XblXstsAuthorizeRequest.java
    pub async fn authorize_xsts(
        &self,
        user_token: &XblUserToken,
        device_token: Option<&XblDeviceToken>,
    ) -> Result<XblXstsToken, MicrosoftAuthError> {
        let request = XstsAuthRequest {
            properties: XstsAuthProperties {
                sandbox_id: "RETAIL".to_string(),
                device_token: device_token.map(|dt| dt.token.clone()),
                user_tokens: vec![user_token.token.clone()],
                title_token: None, // Not used for non-title client IDs
            },
            relying_party: JAVA_XSTS_RELYING_PARTY.to_string(),
            token_type: "JWT".to_string(),
        };

        let response = self
            .client
            .post("https://xsts.auth.xboxlive.com/xsts/authorize")
            .header("Content-Type", "application/json")
            .header("Accept", "application/json")
            .header("x-xbl-contract-version", "1")
            .json(&request)
            .send()
            .await?;

        if !response.status().is_success() {
            // Try to parse XSTS-specific error
            if let Ok(error) = response.json::<XstsErrorResponse>().await {
                return Err(MicrosoftAuthError::XstsFailed(error.x_err));
            }
            return Err(MicrosoftAuthError::XstsFailed(0));
        }

        let api_response: XblApiResponse = response.json().await?;
        let user_hash = api_response
            .display_claims
            .xui
            .first()
            .map(|x| x.uhs.clone())
            .ok_or_else(|| MicrosoftAuthError::XboxLiveFailed("No user hash".to_string()))?;

        // Parse NotAfter timestamp
        let expire_time_ms = chrono::DateTime::parse_from_rfc3339(&api_response.not_after)
            .map(|dt| dt.timestamp_millis())
            .unwrap_or(i64::MAX);

        Ok(XblXstsToken {
            expire_time_ms,
            token: api_response.token,
            user_hash,
        })
    }

    /// Login to Minecraft services
    /// Ported from: net/raphimc/minecraftauth/java/request/MinecraftLauncherLoginRequest.java
    pub async fn minecraft_launcher_login(
        &self,
        xsts_token: &XblXstsToken,
    ) -> Result<MinecraftToken, MicrosoftAuthError> {
        let request = MinecraftLauncherLoginRequest {
            platform: "PC_LAUNCHER".to_string(),
            xtoken: xsts_token.authorization_header(),
        };

        let response = self
            .client
            .post("https://api.minecraftservices.com/launcher/login")
            .header("Content-Type", "application/json")
            .header("Accept", "application/json")
            .json(&request)
            .send()
            .await?;

        if !response.status().is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(MicrosoftAuthError::MinecraftAuthFailed(body));
        }

        let api_response: MinecraftAuthApiResponse = response.json().await?;
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64;

        Ok(MinecraftToken {
            expire_time_ms: now_ms + (api_response.expires_in as i64 * 1000),
            token_type: api_response.token_type,
            token: api_response.access_token,
        })
    }

    /// Get Minecraft profile
    /// Ported from: net/raphimc/minecraftauth/java/request/MinecraftProfileRequest.java
    pub async fn get_minecraft_profile(
        &self,
        minecraft_token: &MinecraftToken,
    ) -> Result<MinecraftProfile, MicrosoftAuthError> {
        let response = self
            .client
            .get("https://api.minecraftservices.com/minecraft/profile")
            .header("Authorization", minecraft_token.authorization_header())
            .send()
            .await?;

        if response.status().as_u16() == 404 {
            return Err(MicrosoftAuthError::NoMinecraftProfile);
        }

        if !response.status().is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(MicrosoftAuthError::MinecraftAuthFailed(body));
        }

        let api_response: MinecraftProfileApiResponse = response.json().await?;

        // Parse UUID - Minecraft API returns undashed UUIDs
        let uuid = if api_response.id.len() == 32 && !api_response.id.contains('-') {
            // Add dashes to undashed UUID: xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx
            let with_dashes = format!(
                "{}-{}-{}-{}-{}",
                &api_response.id[0..8],
                &api_response.id[8..12],
                &api_response.id[12..16],
                &api_response.id[16..20],
                &api_response.id[20..32]
            );
            Uuid::parse_str(&with_dashes)
        } else {
            Uuid::parse_str(&api_response.id)
        }
        .map_err(|e| MicrosoftAuthError::MinecraftAuthFailed(format!("Invalid UUID '{}': {}", api_response.id, e)))?;

        Ok(MinecraftProfile {
            id: uuid,
            name: api_response.name,
        })
    }
}

// =============================================================================
// JavaAuthManager - Ported from java/JavaAuthManager.java
// =============================================================================

/// High-level authentication manager for Minecraft Java Edition
/// Ported from: net/raphimc/minecraftauth/java/JavaAuthManager.java
///
/// Manages the full token chain:
/// MSA → XBL User → XSTS → Minecraft Token → Minecraft Profile
///
/// For Geyser's use case (non-title client ID), the flow is:
/// 1. MSA device code login
/// 2. XBL user authenticate (direct, not SISU)
/// 3. XSTS authorize (without device token is OK)
/// 4. Minecraft launcher login
/// 5. Minecraft profile fetch
pub struct JavaAuthManager {
    client: Arc<MicrosoftAuthClient>,
    msa_token: MsaToken,
    xbl_user_token: Option<XblUserToken>,
    xsts_token: Option<XblXstsToken>,
    minecraft_token: Option<MinecraftToken>,
    minecraft_profile: Option<MinecraftProfile>,
}

/// What of a [`JavaAuthManager`] is saved
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SavedTokens<'a> {
    msa_token: Cow<'a, MsaToken>,
    xbl_user_token: Option<Cow<'a, XblUserToken>>,
    xsts_token: Option<Cow<'a, XblXstsToken>>,
    minecraft_token: Option<Cow<'a, MinecraftToken>>,
    minecraft_profile: Option<Cow<'a, MinecraftProfile>>,
}

/// A saved login that can't be used. It says nothing of what is in it, as that is as good as a password.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SavedLoginError {
    #[error("the saved login can't be read ({0:?} at column {1})")]
    Unreadable(serde_json::error::Category, usize),
    #[error("the saved login has no refresh token")]
    NoRefreshToken,
    #[error("the saved login belongs to another application")]
    OtherApplication,
}

impl From<serde_json::Error> for SavedLoginError {
    /// The text of the error can contain the value that it was about
    fn from(error: serde_json::Error) -> Self {
        Self::Unreadable(error.classify(), error.column())
    }
}

/// The login of a player as MinecraftAuth saves it, which a Java Geyser has in the same file
mod java_save {
    use super::{Deserialize, Uuid};

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct Login {
        pub msa_application_config: ApplicationConfig,
        pub msa_token: MsaToken,
        pub xbl_user_token: Option<XblToken>,
        pub java_xsts_token: Option<XblToken>,
        pub minecraft_token: Option<MinecraftToken>,
        pub minecraft_profile: Option<MinecraftProfile>,
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct ApplicationConfig {
        pub client_id: String,
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct MsaToken {
        pub expire_time_ms: i64,
        pub access_token: String,
        pub refresh_token: Option<String>,
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct XblToken {
        pub expire_time_ms: i64,
        pub token: String,
        pub user_hash: String,
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct MinecraftToken {
        pub expire_time_ms: i64,
        pub r#type: String,
        pub token: String,
    }

    #[derive(Deserialize)]
    pub struct MinecraftProfile {
        pub id: Uuid,
        pub name: String,
    }

    /// Ported from: `MinecraftAuth4To5Migrator.findRefreshToken`
    pub fn find_refresh_token(json: &serde_json::Map<String, serde_json::Value>) -> Option<&str> {
        match json.get("refreshToken") {
            Some(serde_json::Value::String(token)) => Some(token),
            _ => json.values().filter_map(serde_json::Value::as_object).find_map(find_refresh_token),
        }
    }
}

impl JavaAuthManager {
    /// Reads what [`Self::to_json`] wrote, or MinecraftAuth in a Java Geyser
    ///
    /// Ported from: `GeyserSession.authenticateWithAuthChain`, `JavaAuthManager.fromJson`
    pub fn from_json(json: &str) -> Result<Self, SavedLoginError> {
        let saved: serde_json::Map<String, serde_json::Value> = serde_json::from_str(json)?;
        // MinecraftAuth 4
        if saved.contains_key("mcProfile") {
            let refresh_token = java_save::find_refresh_token(&saved).ok_or(SavedLoginError::NoRefreshToken)?;
            let msa_token = MsaToken {
                expire_time_ms: 0,
                access_token: String::new(),
                refresh_token: Some(refresh_token.to_owned()),
            };
            return Ok(Self::new(Arc::new(MicrosoftAuthClient::geyser()), msa_token));
        }
        if saved.contains_key("msaApplicationConfig") {
            return Self::from_java_save(serde_json::from_str(json)?);
        }
        let saved: SavedTokens = serde_json::from_str(json)?;
        Ok(Self {
            client: Arc::new(MicrosoftAuthClient::geyser()),
            msa_token: saved.msa_token.into_owned(),
            xbl_user_token: saved.xbl_user_token.map(Cow::into_owned),
            xsts_token: saved.xsts_token.map(Cow::into_owned),
            minecraft_token: saved.minecraft_token.map(Cow::into_owned),
            minecraft_profile: saved.minecraft_profile.map(Cow::into_owned),
        })
    }

    fn from_java_save(saved: java_save::Login) -> Result<Self, SavedLoginError> {
        // The tokens only count for the application that got them. Geyser always uses this one.
        if saved.msa_application_config.client_id != GEYSER_CLIENT_ID {
            return Err(SavedLoginError::OtherApplication);
        }
        let java_save::MsaToken { expire_time_ms, access_token, refresh_token } = saved.msa_token;
        Ok(Self {
            client: Arc::new(MicrosoftAuthClient::geyser()),
            msa_token: MsaToken { expire_time_ms, access_token, refresh_token },
            xbl_user_token: saved.xbl_user_token.map(|java_save::XblToken { expire_time_ms, token, user_hash }| {
                XblUserToken { expire_time_ms, token, user_hash }
            }),
            xsts_token: saved.java_xsts_token.map(|java_save::XblToken { expire_time_ms, token, user_hash }| {
                XblXstsToken { expire_time_ms, token, user_hash }
            }),
            minecraft_token: saved.minecraft_token.map(|java_save::MinecraftToken { expire_time_ms, r#type, token }| {
                MinecraftToken { expire_time_ms, token_type: r#type, token }
            }),
            minecraft_profile: saved
                .minecraft_profile
                .map(|java_save::MinecraftProfile { id, name }| MinecraftProfile { id, name }),
        })
    }

    /// Everything needed to log in later without asking the player. Contains secrets.
    pub fn to_json(&self) -> serde_json::Result<String> {
        serde_json::to_string(&SavedTokens {
            msa_token: Cow::Borrowed(&self.msa_token),
            xbl_user_token: self.xbl_user_token.as_ref().map(Cow::Borrowed),
            xsts_token: self.xsts_token.as_ref().map(Cow::Borrowed),
            minecraft_token: self.minecraft_token.as_ref().map(Cow::Borrowed),
            minecraft_profile: self.minecraft_profile.as_ref().map(Cow::Borrowed),
        })
    }

    /// Create a new auth manager from an MSA token
    pub fn new(client: Arc<MicrosoftAuthClient>, msa_token: MsaToken) -> Self {
        Self {
            client,
            msa_token,
            xbl_user_token: None,
            xsts_token: None,
            minecraft_token: None,
            minecraft_profile: None,
        }
    }

    /// Get the MSA token
    pub fn msa_token(&self) -> &MsaToken {
        &self.msa_token
    }

    /// Get the XBL user token (if authenticated)
    pub fn xbl_user_token(&self) -> Option<&XblUserToken> {
        self.xbl_user_token.as_ref()
    }

    /// Get the XSTS token (if authenticated)
    pub fn xsts_token(&self) -> Option<&XblXstsToken> {
        self.xsts_token.as_ref()
    }

    /// Get the Minecraft token (if authenticated)
    pub fn minecraft_token(&self) -> Option<&MinecraftToken> {
        self.minecraft_token.as_ref()
    }

    /// Get the Minecraft profile (if fetched)
    pub fn minecraft_profile(&self) -> Option<&MinecraftProfile> {
        self.minecraft_profile.as_ref()
    }

    /// Refresh MSA token if expired
    pub async fn refresh_msa_token(&mut self) -> Result<&MsaToken, MicrosoftAuthError> {
        if self.msa_token.is_expired() {
            self.msa_token = self.client.refresh_msa_token(&self.msa_token).await?;
            // Clear dependent tokens
            self.xbl_user_token = None;
            self.xsts_token = None;
            self.minecraft_token = None;
        }
        Ok(&self.msa_token)
    }

    /// Refresh XBL user token if expired
    pub async fn refresh_xbl_user_token(&mut self) -> Result<&XblUserToken, MicrosoftAuthError> {
        // Ensure MSA token is fresh
        self.refresh_msa_token().await?;

        if self.xbl_user_token.as_ref().is_none_or(Expirable::is_expired) {
            self.xbl_user_token = Some(self.client.authenticate_xbl_user(&self.msa_token).await?);
            // Clear dependent tokens
            self.xsts_token = None;
            self.minecraft_token = None;
        }
        Ok(self.xbl_user_token.as_ref().expect("it is there now"))
    }

    /// Refresh XSTS token if expired
    pub async fn refresh_xsts_token(&mut self) -> Result<&XblXstsToken, MicrosoftAuthError> {
        self.refresh_xbl_user_token().await?;

        if self.xsts_token.as_ref().is_none_or(Expirable::is_expired) {
            let user_token = self.xbl_user_token.as_ref().expect("it was refreshed first");
            self.xsts_token = Some(self.client.authorize_xsts(user_token, None).await?);
            // Clear dependent token
            self.minecraft_token = None;
        }
        Ok(self.xsts_token.as_ref().expect("it is there now"))
    }

    /// Refresh Minecraft token if expired
    pub async fn refresh_minecraft_token(&mut self) -> Result<&MinecraftToken, MicrosoftAuthError> {
        self.refresh_xsts_token().await?;

        if self.minecraft_token.as_ref().is_none_or(Expirable::is_expired) {
            let xsts_token = self.xsts_token.as_ref().expect("it was refreshed first");
            self.minecraft_token = Some(self.client.minecraft_launcher_login(xsts_token).await?);
        }
        Ok(self.minecraft_token.as_ref().expect("it is there now"))
    }

    /// Refresh Minecraft profile
    pub async fn refresh_minecraft_profile(
        &mut self,
    ) -> Result<&MinecraftProfile, MicrosoftAuthError> {
        self.refresh_minecraft_token().await?;

        // Profile doesn't expire, but we need the token to be fresh
        if self.minecraft_profile.is_none() {
            let token = self.minecraft_token.as_ref().expect("it was refreshed first");
            self.minecraft_profile = Some(self.client.get_minecraft_profile(token).await?);
        }
        Ok(self.minecraft_profile.as_ref().expect("it is there now"))
    }

    /// Get up-to-date Minecraft token (refreshing if needed)
    pub async fn get_minecraft_token(&mut self) -> Result<&MinecraftToken, MicrosoftAuthError> {
        self.refresh_minecraft_token().await
    }

    /// Get up-to-date Minecraft profile (refreshing if needed)
    pub async fn get_minecraft_profile(&mut self) -> Result<&MinecraftProfile, MicrosoftAuthError> {
        self.refresh_minecraft_profile().await
    }
}

// =============================================================================
// Convenience functions
// =============================================================================

/// Run complete device code authentication flow
///
/// This matches how Geyser uses MinecraftAuth in PendingMicrosoftAuthentication.java:
/// 1. Create DeviceCodeMsaAuthService
/// 2. Call acquireToken() to get MSA token
/// 3. Create JavaAuthManager with the MSA token
/// 4. Call getMinecraftToken().refresh() and getMinecraftProfile().refresh()
pub async fn authenticate_device_code<F>(
    offline_access: bool,
    device_code_callback: F,
    timeout_secs: u32,
) -> Result<JavaAuthManager, MicrosoftAuthError>
where
    F: FnOnce(&MsaDeviceCode),
{
    let scope = if offline_access {
        SCOPE_OFFLINE_ACCESS
    } else {
        SCOPE_NO_OFFLINE_ACCESS
    };

    let client = Arc::new(MicrosoftAuthClient::new(MsaApplicationConfig::new(
        GEYSER_CLIENT_ID,
        scope,
    )));

    // Step 1: Request device code
    let device_code = client.request_device_code().await?;
    device_code_callback(&device_code);

    // Step 2: Poll for MSA token
    let poll_interval = Duration::from_secs(device_code.interval as u64);
    let start = Instant::now();
    let timeout = Duration::from_secs(timeout_secs as u64);

    let msa_token = loop {
        if start.elapsed() >= timeout {
            return Err(MicrosoftAuthError::Timeout);
        }

        tokio::time::sleep(poll_interval).await;

        match client.poll_for_token(&device_code.device_code).await {
            Ok(token) => break token,
            Err(MicrosoftAuthError::AuthorizationPending) => {}
            Err(e) => return Err(e),
        }
    };

    // Step 3: Create JavaAuthManager and preload tokens
    let mut auth_manager = JavaAuthManager::new(client, msa_token);
    auth_manager.get_minecraft_token().await?;
    auth_manager.get_minecraft_profile().await?;

    Ok(auth_manager)
}

/// Get a human-readable error message for XSTS error codes
pub fn xsts_error_message(error_code: u64) -> &'static str {
    match error_code {
        2148916227 => "Account is banned from Xbox Live",
        2148916229 => "Account is currently banned from Xbox Live",
        2148916233 => "Account doesn't have an Xbox account. Sign up at minecraft.net",
        2148916235 => "Xbox Live is not available in this country",
        2148916236 | 2148916237 => "Account needs adult verification on Xbox page",
        2148916238 => "Account is a child and must be added to a Family by an adult",
        _ => "Unknown Xbox Live error",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_msa_application_config() {
        // Geyser's client ID is UUID format (not a title client ID)
        let config = MsaApplicationConfig::new(GEYSER_CLIENT_ID, SCOPE_OFFLINE_ACCESS);
        assert!(!config.is_title_client_id());

        // Title client IDs are hex format
        let title_config = MsaApplicationConfig::new("00000000402b5328", SCOPE_OFFLINE_ACCESS);
        assert!(title_config.is_title_client_id());
    }

    #[test]
    fn test_xsts_authorization_header() {
        let token = XblXstsToken {
            expire_time_ms: i64::MAX,
            token: "token123".to_string(),
            user_hash: "hash456".to_string(),
        };
        assert_eq!(token.authorization_header(), "XBL3.0 x=hash456;token123");
    }

    #[test]
    fn test_minecraft_authorization_header() {
        let token = MinecraftToken {
            expire_time_ms: i64::MAX,
            token_type: "Bearer".to_string(),
            token: "mc_token".to_string(),
        };
        assert_eq!(token.authorization_header(), "Bearer mc_token");
    }

    #[test]
    fn test_expirable() {
        use std::time::{SystemTime, UNIX_EPOCH};

        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;

        // Expired token
        let expired = MsaToken {
            expire_time_ms: now - 1000,
            access_token: "test".to_string(),
            refresh_token: None,
        };
        assert!(expired.is_expired());

        // Valid token
        let valid = MsaToken {
            expire_time_ms: now + 3600000, // 1 hour from now
            access_token: "test".to_string(),
            refresh_token: None,
        };
        assert!(!valid.is_expired());
    }

    #[test]
    fn a_saved_login_can_be_used_again() {
        let mut manager = JavaAuthManager::new(
            Arc::new(MicrosoftAuthClient::geyser()),
            MsaToken { expire_time_ms: 1, access_token: "access".into(), refresh_token: Some("refresh".into()) },
        );
        manager.minecraft_token =
            Some(MinecraftToken { expire_time_ms: i64::MAX, token_type: "Bearer".into(), token: "minecraft".into() });
        manager.minecraft_profile = Some(MinecraftProfile { id: Uuid::from_u128(5), name: "Player".into() });

        let read = JavaAuthManager::from_json(&manager.to_json().unwrap()).unwrap();
        assert_eq!(read.msa_token().refresh_token.as_deref(), Some("refresh"));
        assert_eq!(read.minecraft_token().unwrap().token, "minecraft");
        assert_eq!(read.minecraft_profile().unwrap().id, Uuid::from_u128(5));
        assert!(read.xsts_token().is_none());
        assert!(JavaAuthManager::from_json("{}").is_err());
    }

    /// As `JavaAuthManager.toJson` writes it, with made-up tokens
    fn java_login(client_id: &str) -> String {
        serde_json::json!({
            "_saveVersion": 1,
            "msaApplicationConfig": {
                "_saveVersion": 1, "clientId": client_id, "scope": SCOPE_OFFLINE_ACCESS, "clientSecret": null,
                "redirectUri": null, "environment": "LIVE",
            },
            "deviceType": "Win32",
            "deviceKeyPair": { "algorithm": "EC", "publicKey": "AA==", "privateKey": "AA==" },
            "deviceId": "00000000-0000-0000-0000-000000000009",
            "msaToken": { "_saveVersion": 1, "expireTimeMs": 1, "accessToken": "access", "refreshToken": "refresh" },
            "xblDeviceToken": { "_saveVersion": 1, "expireTimeMs": 2, "token": "device", "deviceId": "d" },
            "xblUserToken": { "_saveVersion": 1, "expireTimeMs": 3, "token": "user", "userHash": "hash" },
            "javaXstsToken": { "_saveVersion": 1, "expireTimeMs": 4, "token": "xsts", "userHash": "hash" },
            "minecraftToken": { "_saveVersion": 1, "expireTimeMs": 5, "type": "Bearer", "token": "minecraft" },
            "minecraftProfile": { "_saveVersion": 1, "id": "00000000-0000-0000-0000-000000000005", "name": "Player" },
        })
        .to_string()
    }

    #[test]
    fn a_login_of_a_java_geyser_can_be_used() {
        let login = JavaAuthManager::from_json(&java_login(GEYSER_CLIENT_ID)).unwrap();
        // Written in our own form it is still the same
        for login in [JavaAuthManager::from_json(&login.to_json().unwrap()).unwrap(), login] {
            let msa = login.msa_token();
            assert_eq!((msa.expire_time_ms, &*msa.access_token), (1, "access"));
            assert_eq!(msa.refresh_token.as_deref(), Some("refresh"));
            let (user, xsts) = (login.xbl_user_token().unwrap(), login.xsts_token().unwrap());
            assert_eq!((user.expire_time_ms, &*user.token, &*user.user_hash), (3, "user", "hash"));
            assert_eq!((xsts.expire_time_ms, &*xsts.token, &*xsts.user_hash), (4, "xsts", "hash"));
            let token = login.minecraft_token().unwrap();
            assert_eq!((token.expire_time_ms, &*token.authorization_header()), (5, "Bearer minecraft"));
            let profile = login.minecraft_profile().unwrap();
            assert_eq!((profile.id, &*profile.name), (Uuid::from_u128(5), "Player"));
        }
        let other = JavaAuthManager::from_json(&java_login("00000000402b5328")).err();
        assert_eq!(other, Some(SavedLoginError::OtherApplication));
    }

    #[test]
    fn an_old_login_of_a_java_geyser_is_refreshed() {
        // MinecraftAuth 4 nests each step in the next one
        let old = r#"{"mcProfile":{"id":"5","mcToken":{"xblXsts":{"initialXblSession":{"msaToken":
            {"expireTimeMs":9,"accessToken":"old","refreshToken":"refresh"}}}}},"playerCertificates":{}}"#;
        let login = JavaAuthManager::from_json(old).unwrap();
        assert_eq!(login.msa_token().refresh_token.as_deref(), Some("refresh"));
        assert!(login.msa_token().is_expired() && login.minecraft_token().is_none());
        assert_eq!(JavaAuthManager::from_json(r#"{"mcProfile":{}}"#).err(), Some(SavedLoginError::NoRefreshToken));
    }

    #[test]
    fn a_broken_login_does_not_tell_its_secrets() {
        let login = java_login(GEYSER_CLIENT_ID);
        for broken in [login.replace(":5,", ":\"secret\","), r#"{"msaToken":"secret"}"#.into(), "\"secret\"".into()] {
            let error = JavaAuthManager::from_json(&broken).err().unwrap();
            assert!(!format!("{error} {error:?}").contains("secret"), "{error}");
        }
    }

    #[test]
    fn test_xsts_error_messages() {
        assert!(xsts_error_message(2148916233).contains("Xbox account"));
        assert!(xsts_error_message(2148916238).contains("child"));
        assert!(xsts_error_message(2148916227).contains("banned"));
    }

    /// Panics are caught, and the player still wants to log in
    #[test]
    fn a_login_is_refreshed_after_a_panic() {
        let token = MsaToken {
            expire_time_ms: 0,
            access_token: String::new(),
            refresh_token: None,
        };
        let holder = Holder::new(move || Ok(token.clone()));
        std::thread::scope(|scope| {
            let panicked = scope.spawn(|| {
                let _held = holder.value.lock();
                panic!("on purpose");
            });
            panicked.join().unwrap_err();
        });
        assert!(holder.is_expired() && holder.get_up_to_date().is_ok());
    }
}
