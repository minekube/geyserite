//! Pending Microsoft authentication task cache
//!
//! Ported from: org/geysermc/geyser/session/PendingMicrosoftAuthentication.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/PendingMicrosoftAuthentication.java
//!
//! Permits users to exit the server while they authorize Geyser to access
//! their Microsoft account. Tasks are cached by XUID and expire after timeout.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use parking_lot::RwLock;
use tokio::sync::oneshot;

use crate::auth::microsoft::{
    authenticate_device_code, JavaAuthManager, MicrosoftAuthError, MsaDeviceCode,
};
use crate::privacy::PrivacyPolicy;

/// Authentication result after successful Microsoft login
#[derive(Clone)]
pub struct AuthenticationResult {
    /// The JavaAuthManager containing all tokens
    pub auth_manager: Arc<RwLock<JavaAuthManager>>,
    /// Minecraft access token (for convenience)
    pub access_token: String,
    /// Minecraft username
    pub username: String,
    /// Minecraft UUID (dashed format)
    pub uuid: String,
    /// Xbox User ID (XUID) - derived from session
    pub xuid: String,
}

/// Authentication task state
pub enum AuthTaskState {
    /// Waiting for device code
    Pending,
    /// Device code received, waiting for user to authenticate
    WaitingForUser(MsaDeviceCode),
    /// Polling for token
    Polling,
    /// Authentication completed successfully
    Completed(AuthenticationResult),
    /// Authentication failed
    Failed(String),
    /// Task was cancelled
    Cancelled,
}

// These types carry access tokens and player identities. Keep their Debug output bounded so a
// future diagnostic cannot bypass the runtime logging policy by formatting task state directly.
impl std::fmt::Debug for AuthenticationResult {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AuthenticationResult")
            .field("player_details", &"<withheld>")
            .finish()
    }
}

impl std::fmt::Debug for AuthTaskState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let state = match self {
            Self::Pending => "Pending",
            Self::WaitingForUser(_) => "WaitingForUser",
            Self::Polling => "Polling",
            Self::Completed(_) => "Completed",
            Self::Failed(_) => "Failed",
            Self::Cancelled => "Cancelled",
        };
        f.write_str(state)
    }
}

impl Clone for AuthTaskState {
    fn clone(&self) -> Self {
        match self {
            AuthTaskState::Pending => AuthTaskState::Pending,
            AuthTaskState::WaitingForUser(code) => AuthTaskState::WaitingForUser(code.clone()),
            AuthTaskState::Polling => AuthTaskState::Polling,
            AuthTaskState::Completed(result) => AuthTaskState::Completed(result.clone()),
            AuthTaskState::Failed(msg) => AuthTaskState::Failed(msg.clone()),
            AuthTaskState::Cancelled => AuthTaskState::Cancelled,
        }
    }
}

/// A pending authentication task
pub struct AuthenticationTask {
    /// User key (XUID) for this task
    user_key: String,
    /// Timeout in seconds
    timeout_sec: u32,
    /// When this task was created
    created_at: Instant,
    /// Current state
    state: RwLock<AuthTaskState>,
    /// Cancellation sender
    cancel_tx: RwLock<Option<oneshot::Sender<()>>>,
}

impl AuthenticationTask {
    /// Create a new authentication task
    pub fn new(user_key: String, timeout_sec: u32) -> Self {
        Self {
            user_key,
            timeout_sec,
            created_at: Instant::now(),
            state: RwLock::new(AuthTaskState::Pending),
            cancel_tx: RwLock::new(None),
        }
    }

    /// Get the user key (XUID)
    pub fn user_key(&self) -> &str {
        &self.user_key
    }

    /// Get the timeout in seconds
    pub fn timeout_sec(&self) -> u32 {
        self.timeout_sec
    }

    /// Check if this task has expired
    pub fn is_expired(&self) -> bool {
        self.created_at.elapsed() > Duration::from_secs(self.timeout_sec as u64)
    }

    /// Get the current state
    pub fn state(&self) -> AuthTaskState {
        self.state.read().clone()
    }

    /// Set the device code (transitions from Pending to WaitingForUser)
    pub fn set_device_code(&self, code: MsaDeviceCode) {
        *self.state.write() = AuthTaskState::WaitingForUser(code);
    }

    /// Set to polling state
    pub fn set_polling(&self) {
        *self.state.write() = AuthTaskState::Polling;
    }

    /// Complete the authentication
    pub fn complete(&self, result: AuthenticationResult) {
        *self.state.write() = AuthTaskState::Completed(result);
    }

    /// Fail the authentication
    pub fn fail(&self, error: String) {
        *self.state.write() = AuthTaskState::Failed(error);
    }

    /// Cancel the authentication
    pub fn cancel(&self) {
        *self.state.write() = AuthTaskState::Cancelled;
        if let Some(tx) = self.cancel_tx.write().take() {
            let _ = tx.send(());
        }
    }

    /// Reset a running flow
    pub fn reset_running_flow(&self) {
        self.cancel();
        *self.state.write() = AuthTaskState::Pending;
    }

    /// Set the cancellation channel
    pub fn set_cancel_channel(&self, tx: oneshot::Sender<()>) {
        *self.cancel_tx.write() = Some(tx);
    }

    /// Check if authentication is complete
    pub fn is_complete(&self) -> bool {
        matches!(&*self.state.read(), AuthTaskState::Completed(_))
    }

    /// Get the authentication result if complete
    pub fn get_result(&self) -> Option<AuthenticationResult> {
        match &*self.state.read() {
            AuthTaskState::Completed(result) => Some(result.clone()),
            _ => None,
        }
    }

    /// Perform the Microsoft login flow
    ///
    /// Ported from: PendingMicrosoftAuthentication.AuthenticationTask.performLoginAttempt()
    ///
    /// This spawns an async task that:
    /// 1. Requests a device code from Microsoft
    /// 2. Updates state to WaitingForUser with the device code
    /// 3. Polls for the token
    /// 4. Completes the Xbox Live -> XSTS -> Minecraft flow
    /// 5. Updates state to Completed or Failed
    ///
    /// Returns a future that can be awaited for the result.
    pub async fn perform_login(
        self: &Arc<Self>,
        offline_access: bool,
    ) -> Result<AuthenticationResult, MicrosoftAuthError> {
        let task = Arc::clone(self);

        // Use the authenticate_device_code function which matches how Geyser uses MinecraftAuth
        let auth_manager = authenticate_device_code(
            offline_access,
            |device_code| {
                // Update state with device code
                task.set_device_code(device_code.clone());
            },
            self.timeout_sec,
        )
        .await?;

        // Extract the profile info before moving auth_manager
        let profile = auth_manager
            .minecraft_profile()
            .ok_or_else(|| MicrosoftAuthError::NoMinecraftProfile)?
            .clone();

        let token = auth_manager
            .minecraft_token()
            .ok_or_else(|| MicrosoftAuthError::MinecraftAuthFailed("No token".to_string()))?
            .clone();

        let auth_result = AuthenticationResult {
            auth_manager: Arc::new(RwLock::new(auth_manager)),
            access_token: token.token.clone(),
            username: profile.name.clone(),
            uuid: profile.id.to_string(),
            xuid: self.user_key.clone(),
        };

        self.complete(auth_result.clone());
        Ok(auth_result)
    }
}

impl std::fmt::Debug for AuthenticationTask {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AuthenticationTask")
            .field("timeout_sec", &self.timeout_sec)
            .field("expired", &self.is_expired())
            .finish()
    }
}

/// Pending Microsoft authentication cache
///
/// Ported from: org/geysermc/geyser/session/PendingMicrosoftAuthentication.java
///
/// Stores authentication tasks by XUID, allowing users to disconnect
/// and reconnect while their authentication is pending.
pub struct PendingMicrosoftAuthentication {
    /// Timeout in seconds for authentication tasks
    timeout_sec: u32,
    /// Shared runtime policy for XUID diagnostics.
    privacy_policy: Arc<PrivacyPolicy>,
    /// Cache of authentication tasks by user key (XUID)
    tasks: RwLock<HashMap<String, Arc<AuthenticationTask>>>,
    /// Whether to store server information (for GeyserConnect)
    store_server_info: RwLock<bool>,
}

impl PendingMicrosoftAuthentication {
    /// Create a new pending authentication cache
    /// Compatibility constructor. Standalone caches fail closed; Geyser uses
    /// [`Self::new_with_privacy_policy`] to share its live runtime policy.
    pub fn new(timeout_seconds: u32) -> Self {
        Self::new_with_privacy_policy(timeout_seconds, Arc::new(PrivacyPolicy::new(false)))
    }

    pub(crate) fn new_with_privacy_policy(
        timeout_seconds: u32,
        privacy_policy: Arc<PrivacyPolicy>,
    ) -> Self {
        Self {
            timeout_sec: timeout_seconds,
            privacy_policy,
            tasks: RwLock::new(HashMap::new()),
            store_server_info: RwLock::new(false),
        }
    }

    /// Get an existing task by user key (XUID)
    pub fn get_task(&self, user_key: &str) -> Option<Arc<AuthenticationTask>> {
        let tasks = self.tasks.read();
        tasks.get(user_key).cloned()
    }

    /// Get or create a task for the given user key (XUID)
    pub fn get_or_create_task(&self, user_key: &str) -> Arc<AuthenticationTask> {
        // First check if we have an existing non-expired task
        {
            let tasks = self.tasks.read();
            if let Some(task) = tasks.get(user_key) {
                if !task.is_expired() {
                    return task.clone();
                }
            }
        }

        // Create new task
        let task = Arc::new(AuthenticationTask::new(
            user_key.to_string(),
            self.timeout_sec,
        ));

        let mut tasks = self.tasks.write();
        tasks.insert(user_key.to_string(), task.clone());
        task
    }

    /// Remove a task (cleanup)
    pub fn remove_task(&self, user_key: &str) {
        let mut tasks = self.tasks.write();
        if let Some(task) = tasks.remove(user_key) {
            tracing::debug!("Cleaned up authentication task for {}", self.privacy_policy.detail(user_key));
            task.cancel();
        }
    }

    /// Clean up expired tasks
    pub fn cleanup_expired(&self) {
        let mut tasks = self.tasks.write();
        tasks.retain(|key, task| {
            if task.is_expired() {
                tracing::debug!("Removing expired authentication task for {}", self.privacy_policy.detail(key));
                task.cancel();
                false
            } else {
                true
            }
        });
    }

    /// Enable storing server information (for GeyserConnect)
    pub fn set_store_server_information(&self) {
        *self.store_server_info.write() = true;
    }

    /// Check if server information storage is enabled
    pub fn stores_server_information(&self) -> bool {
        *self.store_server_info.read()
    }

    /// Get the timeout in seconds
    pub fn timeout_sec(&self) -> u32 {
        self.timeout_sec
    }
}

impl Default for PendingMicrosoftAuthentication {
    fn default() -> Self {
        Self::new(120)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_authentication_task_creation() {
        let task = AuthenticationTask::new("test_xuid".to_string(), 60);
        assert_eq!(task.user_key(), "test_xuid");
        assert_eq!(task.timeout_sec(), 60);
        assert!(!task.is_expired());
        assert!(matches!(task.state(), AuthTaskState::Pending));
    }

    #[test]
    fn task_debug_output_never_exposes_identity_or_failure_detail() {
        let task = AuthenticationTask::new("2533274791234567".to_string(), 60);
        task.fail("Alex at 203.0.113.42:19132".to_string());

        let task_debug = format!("{task:?}");
        let state_debug = format!("{:?}", task.state());
        assert!(!task_debug.contains("2533274791234567"));
        assert!(!state_debug.contains("Alex"));
        assert!(!state_debug.contains("203.0.113.42"));
        assert_eq!(state_debug, "Failed");
    }

    #[test]
    fn test_authentication_task_state_transitions() {
        let task = AuthenticationTask::new("test_xuid".to_string(), 60);

        // Set device code
        let code = MsaDeviceCode {
            user_code: "ABC123".to_string(),
            verification_uri: "https://microsoft.com/link".to_string(),
            device_code: "device_code_123".to_string(),
            interval: 5,
            expires_in: 900,
            message: "Go to https://microsoft.com/link".to_string(),
        };
        task.set_device_code(code.clone());
        assert!(matches!(task.state(), AuthTaskState::WaitingForUser(_)));

        // Set polling
        task.set_polling();
        assert!(matches!(task.state(), AuthTaskState::Polling));
    }

    #[test]
    fn test_pending_auth_cache() {
        let cache = PendingMicrosoftAuthentication::new(60);

        // Get or create should create a new task
        let task1 = cache.get_or_create_task("xuid1");
        assert_eq!(task1.user_key(), "xuid1");

        // Get or create again should return same task
        let task2 = cache.get_or_create_task("xuid1");
        assert!(Arc::ptr_eq(&task1, &task2));

        // Remove task
        cache.remove_task("xuid1");
        assert!(cache.get_task("xuid1").is_none());
    }

    #[test]
    fn test_device_code() {
        let code = MsaDeviceCode {
            user_code: "ABCD-1234".to_string(),
            verification_uri: "https://microsoft.com/link".to_string(),
            device_code: "device123".to_string(),
            interval: 5,
            expires_in: 900,
            message: "Go to the URL".to_string(),
        };

        assert_eq!(code.user_code, "ABCD-1234");
        assert_eq!(code.verification_uri, "https://microsoft.com/link");
    }
}
