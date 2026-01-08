//! Microsoft OAuth authentication for Minecraft Java Edition
//!
//! Ported from: net/raphimc/minecraftauth/msa/service/impl/DeviceCodeMsaAuthService.java
//! Link: https://github.com/RaphiMC/MinecraftAuth/blob/main/src/main/java/net/raphimc/minecraftauth/msa/service/impl/DeviceCodeMsaAuthService.java
//!
//! Also references:
//! - net/raphimc/minecraftauth/xbl/ - Xbox Live authentication
//! - net/raphimc/minecraftauth/java/ - Minecraft Java token exchange
//!
//! Implements the Microsoft Authentication Scheme for Minecraft:
//! 1. Microsoft OAuth device code flow
//! 2. Xbox Live token exchange
//! 3. XSTS token exchange
//! 4. Minecraft token exchange
//! 5. Minecraft profile fetch

use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::time::Duration;
use thiserror::Error;

/// Geyser's registered Microsoft Azure application client ID
pub const GEYSER_CLIENT_ID: &str = "204cefd1-4818-4de1-b98d-513fae875d88";

/// Microsoft OAuth tenant for consumer accounts (required for Xbox Live)
pub const MS_TENANT: &str = "consumers";

/// Scope for Xbox Live authentication with offline access (allows refresh tokens)
/// Ported from: MsaConstants.SCOPE_OFFLINE_ACCESS
pub const XBOX_LIVE_SCOPE: &str = "XboxLive.signin XboxLive.offline_access";

/// Scope without offline access
/// Ported from: MsaConstants.SCOPE_NO_OFFLINE_ACCESS
pub const XBOX_LIVE_SCOPE_NO_OFFLINE: &str = "XboxLive.signin";

/// Microsoft device code endpoint
pub fn device_code_url() -> String {
    format!(
        "https://login.microsoftonline.com/{}/oauth2/v2.0/devicecode",
        MS_TENANT
    )
}

/// Microsoft token endpoint
pub fn token_url() -> String {
    format!(
        "https://login.microsoftonline.com/{}/oauth2/v2.0/token",
        MS_TENANT
    )
}

/// Xbox Live authentication endpoint
pub const XBOX_LIVE_AUTH_URL: &str = "https://user.auth.xboxlive.com/user/authenticate";

/// XSTS token endpoint
pub const XSTS_AUTH_URL: &str = "https://xsts.auth.xboxlive.com/xsts/authorize";

/// Minecraft authentication endpoint (launcher login)
/// Ported from: MinecraftLauncherLoginRequest.java
pub const MINECRAFT_AUTH_URL: &str = "https://api.minecraftservices.com/launcher/login";

/// Minecraft profile endpoint
pub const MINECRAFT_PROFILE_URL: &str = "https://api.minecraftservices.com/minecraft/profile";

/// Minecraft entitlements endpoint (game ownership check)
pub const MINECRAFT_ENTITLEMENTS_URL: &str =
    "https://api.minecraftservices.com/entitlements/mcstore";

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
}

/// Device code response from Microsoft
#[derive(Debug, Clone, Deserialize)]
pub struct DeviceCodeResponse {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    pub expires_in: u32,
    pub interval: u32,
    pub message: String,
}

/// Token response from Microsoft
#[derive(Debug, Clone, Deserialize)]
pub struct MsaTokenResponse {
    pub token_type: String,
    pub scope: String,
    pub expires_in: u32,
    pub access_token: String,
    #[serde(default)]
    pub refresh_token: Option<String>,
}

/// Error response from Microsoft token endpoint
#[derive(Debug, Clone, Deserialize)]
pub struct MsaErrorResponse {
    pub error: String,
    #[serde(default)]
    pub error_description: Option<String>,
}

/// Xbox Live authentication request
#[derive(Debug, Serialize)]
#[serde(rename_all = "PascalCase")]
struct XboxLiveAuthRequest {
    properties: XboxLiveProperties,
    relying_party: String,
    token_type: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "PascalCase")]
struct XboxLiveProperties {
    auth_method: String,
    site_name: String,
    rps_ticket: String,
}

/// Xbox Live authentication response
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct XboxLiveResponse {
    pub token: String,
    pub display_claims: XboxDisplayClaims,
}

#[derive(Debug, Clone, Deserialize)]
pub struct XboxDisplayClaims {
    pub xui: Vec<XboxUserInfo>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct XboxUserInfo {
    pub uhs: String,
}

/// XSTS authentication request
#[derive(Debug, Serialize)]
#[serde(rename_all = "PascalCase")]
struct XstsAuthRequest {
    properties: XstsProperties,
    relying_party: String,
    token_type: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "PascalCase")]
struct XstsProperties {
    sandbox_id: String,
    user_tokens: Vec<String>,
}

/// XSTS error response
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct XstsErrorResponse {
    #[serde(rename = "XErr")]
    pub x_err: u64,
    pub message: String,
}

/// Minecraft launcher login request
/// Ported from: MinecraftLauncherLoginRequest.java
#[derive(Debug, Serialize)]
struct MinecraftAuthRequest {
    platform: String,
    xtoken: String,
}

/// Minecraft authentication response
#[derive(Debug, Clone, Deserialize)]
pub struct MinecraftAuthResponse {
    pub access_token: String,
    pub token_type: String,
    pub expires_in: u32,
    pub username: String,
}

/// Minecraft profile response
#[derive(Debug, Clone, Deserialize)]
pub struct MinecraftProfile {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub skins: Vec<MinecraftSkin>,
    #[serde(default)]
    pub capes: Vec<MinecraftCape>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MinecraftSkin {
    pub id: String,
    pub state: String,
    pub url: String,
    pub variant: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MinecraftCape {
    pub id: String,
    pub state: String,
    pub url: String,
    pub alias: String,
}

/// Complete authentication result
#[derive(Debug, Clone)]
pub struct MinecraftAuthResult {
    /// Minecraft access token
    pub access_token: String,
    /// Minecraft username
    pub username: String,
    /// Minecraft UUID (without dashes)
    pub uuid: String,
    /// Xbox User Hash
    pub user_hash: String,
    /// XSTS token (for potential future use)
    pub xsts_token: String,
    /// Refresh token (if offline_access was requested)
    pub refresh_token: Option<String>,
    /// Token expiry in seconds
    pub expires_in: u32,
}

/// Microsoft authentication client
pub struct MicrosoftAuth {
    client: Client,
    client_id: String,
}

impl MicrosoftAuth {
    /// Create a new Microsoft auth client with default (Geyser) client ID
    pub fn new() -> Self {
        Self::with_client_id(GEYSER_CLIENT_ID.to_string())
    }

    /// Create a new Microsoft auth client with custom client ID
    pub fn with_client_id(client_id: String) -> Self {
        let client = Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .expect("Failed to create HTTP client");

        Self { client, client_id }
    }

    /// Step 1: Request device code for user authentication
    pub async fn request_device_code(
        &self,
        offline_access: bool,
    ) -> Result<DeviceCodeResponse, MicrosoftAuthError> {
        let scope = if offline_access {
            XBOX_LIVE_SCOPE
        } else {
            XBOX_LIVE_SCOPE_NO_OFFLINE
        };

        let response = self
            .client
            .post(device_code_url())
            .form(&[("client_id", &self.client_id), ("scope", &scope.to_string())])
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

    /// Step 2: Poll for Microsoft access token
    pub async fn poll_for_token(
        &self,
        device_code: &str,
    ) -> Result<MsaTokenResponse, MicrosoftAuthError> {
        let response = self
            .client
            .post(token_url())
            .form(&[
                ("client_id", &self.client_id),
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

        Ok(response.json().await?)
    }

    /// Step 3: Exchange Microsoft access token for Xbox Live token
    ///
    /// Ported from: XblUserAuthenticateRequest.java
    pub async fn authenticate_xbox_live(
        &self,
        msa_access_token: &str,
    ) -> Result<XboxLiveResponse, MicrosoftAuthError> {
        let request = XboxLiveAuthRequest {
            properties: XboxLiveProperties {
                auth_method: "RPS".to_string(),
                site_name: "user.auth.xboxlive.com".to_string(),
                // MinecraftAuth uses "d=" for non-title client IDs (like Geyser's)
                rps_ticket: format!("d={}", msa_access_token),
            },
            relying_party: "http://auth.xboxlive.com".to_string(),
            token_type: "JWT".to_string(),
        };

        let response = self
            .client
            .post(XBOX_LIVE_AUTH_URL)
            .header("Content-Type", "application/json")
            .header("Accept", "application/json")
            // Required by MinecraftAuth - XblUserAuthenticateRequest.java
            .header("x-xbl-contract-version", "1")
            .json(&request)
            .send()
            .await?;

        if !response.status().is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(MicrosoftAuthError::XboxLiveFailed(body));
        }

        Ok(response.json().await?)
    }

    /// Step 4: Exchange Xbox Live token for XSTS token
    ///
    /// Ported from: XblXstsAuthorizeRequest.java
    /// Uses JAVA_XSTS_RELYING_PARTY from XblConstants.java
    pub async fn authenticate_xsts(
        &self,
        xbox_live_token: &str,
    ) -> Result<XboxLiveResponse, MicrosoftAuthError> {
        let request = XstsAuthRequest {
            properties: XstsProperties {
                sandbox_id: "RETAIL".to_string(),
                user_tokens: vec![xbox_live_token.to_string()],
            },
            // XblConstants.JAVA_XSTS_RELYING_PARTY
            relying_party: "rp://api.minecraftservices.com/".to_string(),
            token_type: "JWT".to_string(),
        };

        let response = self
            .client
            .post(XSTS_AUTH_URL)
            .header("Content-Type", "application/json")
            .header("Accept", "application/json")
            // Required by MinecraftAuth - XblXstsAuthorizeRequest.java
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

        Ok(response.json().await?)
    }

    /// Step 5: Exchange XSTS token for Minecraft access token
    ///
    /// Ported from: MinecraftLauncherLoginRequest.java
    pub async fn authenticate_minecraft(
        &self,
        user_hash: &str,
        xsts_token: &str,
    ) -> Result<MinecraftAuthResponse, MicrosoftAuthError> {
        // XblXstsToken.getAuthorizationHeader() format
        let xtoken = format!("XBL3.0 x={};{}", user_hash, xsts_token);

        let request = MinecraftAuthRequest {
            platform: "PC_LAUNCHER".to_string(),
            xtoken,
        };

        let response = self
            .client
            .post(MINECRAFT_AUTH_URL)
            .header("Content-Type", "application/json")
            .header("Accept", "application/json")
            .json(&request)
            .send()
            .await?;

        if !response.status().is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(MicrosoftAuthError::MinecraftAuthFailed(body));
        }

        Ok(response.json().await?)
    }

    /// Step 6: Get Minecraft profile
    ///
    /// Ported from: MinecraftProfileRequest.java
    pub async fn get_minecraft_profile(
        &self,
        access_token: &str,
    ) -> Result<MinecraftProfile, MicrosoftAuthError> {
        let response = self
            .client
            .get(MINECRAFT_PROFILE_URL)
            .header("Authorization", format!("Bearer {}", access_token))
            .send()
            .await?;

        if response.status().as_u16() == 404 {
            return Err(MicrosoftAuthError::NoMinecraftProfile);
        }

        if !response.status().is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(MicrosoftAuthError::MinecraftAuthFailed(body));
        }

        Ok(response.json().await?)
    }

    /// Complete authentication flow from Microsoft access token
    pub async fn authenticate_from_msa_token(
        &self,
        msa_token: &MsaTokenResponse,
    ) -> Result<MinecraftAuthResult, MicrosoftAuthError> {
        // Step 3: Xbox Live
        let xbox_response = self.authenticate_xbox_live(&msa_token.access_token).await?;
        let user_hash = xbox_response
            .display_claims
            .xui
            .first()
            .map(|x| x.uhs.clone())
            .ok_or_else(|| MicrosoftAuthError::XboxLiveFailed("No user hash".to_string()))?;

        // Step 4: XSTS
        let xsts_response = self.authenticate_xsts(&xbox_response.token).await?;

        // Step 5: Minecraft
        let mc_response = self
            .authenticate_minecraft(&user_hash, &xsts_response.token)
            .await?;

        // Step 6: Profile
        let profile = self.get_minecraft_profile(&mc_response.access_token).await?;

        Ok(MinecraftAuthResult {
            access_token: mc_response.access_token,
            username: profile.name,
            uuid: profile.id,
            user_hash,
            xsts_token: xsts_response.token,
            refresh_token: msa_token.refresh_token.clone(),
            expires_in: mc_response.expires_in,
        })
    }

    /// Run complete device code authentication flow
    ///
    /// This is the main entry point for authentication. It:
    /// 1. Requests a device code
    /// 2. Polls for the Microsoft token
    /// 3. Exchanges for Xbox Live token
    /// 4. Exchanges for XSTS token
    /// 5. Exchanges for Minecraft token
    /// 6. Fetches the Minecraft profile
    ///
    /// The callback is called with the device code info so the user can be shown
    /// the verification URL and user code.
    pub async fn authenticate_device_code<F>(
        &self,
        offline_access: bool,
        device_code_callback: F,
        timeout_secs: u32,
    ) -> Result<MinecraftAuthResult, MicrosoftAuthError>
    where
        F: FnOnce(&DeviceCodeResponse),
    {
        // Step 1: Request device code
        let device_code = self.request_device_code(offline_access).await?;

        // Call the callback with device code info
        device_code_callback(&device_code);

        // Step 2: Poll for token
        let poll_interval = Duration::from_secs(device_code.interval as u64);
        let start = std::time::Instant::now();
        let timeout = Duration::from_secs(timeout_secs as u64);

        let msa_token = loop {
            if start.elapsed() >= timeout {
                return Err(MicrosoftAuthError::Timeout);
            }

            tokio::time::sleep(poll_interval).await;

            match self.poll_for_token(&device_code.device_code).await {
                Ok(token) => break token,
                Err(MicrosoftAuthError::AuthorizationPending) => continue,
                Err(e) => return Err(e),
            }
        };

        // Steps 3-6: Complete authentication
        self.authenticate_from_msa_token(&msa_token).await
    }

    /// Refresh an existing token using refresh token
    pub async fn refresh_token(
        &self,
        refresh_token: &str,
    ) -> Result<MsaTokenResponse, MicrosoftAuthError> {
        let response = self
            .client
            .post(token_url())
            .form(&[
                ("client_id", &self.client_id),
                ("grant_type", &"refresh_token".to_string()),
                ("refresh_token", &refresh_token.to_string()),
                ("scope", &XBOX_LIVE_SCOPE.to_string()),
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
}

impl Default for MicrosoftAuth {
    fn default() -> Self {
        Self::new()
    }
}

/// Get a human-readable error message for XSTS error codes
pub fn xsts_error_message(error_code: u64) -> &'static str {
    match error_code {
        2148916227 => "Account is banned from Xbox Live",
        2148916229 => "Account is currently banned from Xbox Live",
        2148916233 => "Account doesn't have an Xbox account. Sign up at minecraft.net",
        2148916235 => "Xbox Live is not available in this country",
        2148916236 | 2148916237 => "Account needs adult verification on Xbox page",
        2148916238 => {
            "Account is a child and must be added to a Family by an adult"
        }
        _ => "Unknown Xbox Live error",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_device_code_url() {
        let url = device_code_url();
        assert!(url.contains("consumers"));
        assert!(url.contains("devicecode"));
    }

    #[test]
    fn test_token_url() {
        let url = token_url();
        assert!(url.contains("consumers"));
        assert!(url.contains("token"));
    }

    #[test]
    fn test_xsts_error_messages() {
        assert!(xsts_error_message(2148916233).contains("Xbox account"));
        assert!(xsts_error_message(2148916238).contains("child"));
        assert!(xsts_error_message(2148916227).contains("banned"));
    }

    #[test]
    fn test_microsoft_auth_creation() {
        let auth = MicrosoftAuth::new();
        assert_eq!(auth.client_id, GEYSER_CLIENT_ID);

        let auth2 = MicrosoftAuth::with_client_id("custom-id".to_string());
        assert_eq!(auth2.client_id, "custom-id");
    }
}
