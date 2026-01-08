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

use crate::auth::microsoft::{MicrosoftAuth, MicrosoftAuthError};

/// Microsoft device code for user authentication
///
/// Based on the OAuth 2.0 device authorization grant response.
#[derive(Debug, Clone)]
pub struct MsaDeviceCode {
    /// The user code to display to the user
    pub user_code: String,
    /// The verification URI (e.g., "https://microsoft.com/link")
    pub verification_uri: String,
    /// The device code used for polling
    pub device_code: String,
    /// Polling interval in seconds
    pub interval: u32,
    /// Expiry time in seconds
    pub expires_in: u32,
}

/// Authentication result after successful Microsoft login
#[derive(Debug, Clone)]
pub struct AuthenticationResult {
    /// Minecraft access token
    pub access_token: String,
    /// Minecraft username
    pub username: String,
    /// Minecraft UUID
    pub uuid: String,
    /// Xbox User ID (XUID)
    pub xuid: String,
}

/// Authentication task state
#[derive(Debug)]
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
        match &*self.state.read() {
            AuthTaskState::Pending => AuthTaskState::Pending,
            AuthTaskState::WaitingForUser(code) => AuthTaskState::WaitingForUser(code.clone()),
            AuthTaskState::Polling => AuthTaskState::Polling,
            AuthTaskState::Completed(result) => AuthTaskState::Completed(result.clone()),
            AuthTaskState::Failed(msg) => AuthTaskState::Failed(msg.clone()),
            AuthTaskState::Cancelled => AuthTaskState::Cancelled,
        }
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
        let auth_client = MicrosoftAuth::new();

        // Step 1: Request device code
        let device_code = auth_client.request_device_code(offline_access).await?;

        // Update state with device code
        self.set_device_code(MsaDeviceCode {
            user_code: device_code.user_code.clone(),
            verification_uri: device_code.verification_uri.clone(),
            device_code: device_code.device_code.clone(),
            interval: device_code.interval,
            expires_in: device_code.expires_in,
        });

        // Step 2: Poll for token
        self.set_polling();
        let poll_interval = Duration::from_secs(device_code.interval as u64);
        let start = Instant::now();
        let timeout = Duration::from_secs(self.timeout_sec as u64);

        let msa_token = loop {
            if start.elapsed() >= timeout {
                self.fail("Timeout waiting for user authentication".to_string());
                return Err(MicrosoftAuthError::Timeout);
            }

            // Check if cancelled
            if matches!(&*self.state.read(), AuthTaskState::Cancelled) {
                return Err(MicrosoftAuthError::Cancelled);
            }

            tokio::time::sleep(poll_interval).await;

            match auth_client.poll_for_token(&device_code.device_code).await {
                Ok(token) => break token,
                Err(MicrosoftAuthError::AuthorizationPending) => continue,
                Err(e) => {
                    self.fail(format!("Authentication failed: {}", e));
                    return Err(e);
                }
            }
        };

        // Steps 3-6: Complete authentication
        match auth_client.authenticate_from_msa_token(&msa_token).await {
            Ok(result) => {
                let auth_result = AuthenticationResult {
                    access_token: result.access_token.clone(),
                    username: result.username.clone(),
                    uuid: result.uuid.clone(),
                    xuid: self.user_key.clone(),
                };
                self.complete(auth_result.clone());
                Ok(auth_result)
            }
            Err(e) => {
                self.fail(format!("Minecraft authentication failed: {}", e));
                Err(e)
            }
        }
    }
}

impl std::fmt::Debug for AuthenticationTask {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AuthenticationTask")
            .field("user_key", &self.user_key)
            .field("timeout_sec", &self.timeout_sec)
            .field("expired", &self.is_expired())
            .finish()
    }
}

/// Pending Microsoft authentication cache
///
/// Stores authentication tasks by XUID, allowing users to disconnect
/// and reconnect while their authentication is pending.
pub struct PendingMicrosoftAuthentication {
    /// Timeout in seconds for authentication tasks
    timeout_sec: u32,
    /// Cache of authentication tasks by user key (XUID)
    tasks: RwLock<HashMap<String, Arc<AuthenticationTask>>>,
    /// Whether to store server information (for GeyserConnect)
    store_server_info: RwLock<bool>,
}

impl PendingMicrosoftAuthentication {
    /// Create a new pending authentication cache
    pub fn new(timeout_seconds: u32) -> Self {
        Self {
            timeout_sec: timeout_seconds,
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
            tracing::debug!("Cleaned up authentication task for {}", user_key);
            task.cancel();
        }
    }

    /// Clean up expired tasks
    pub fn cleanup_expired(&self) {
        let mut tasks = self.tasks.write();
        tasks.retain(|key, task| {
            if task.is_expired() {
                tracing::debug!("Removing expired authentication task for {}", key);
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
        // Default timeout of 120 seconds (2 minutes)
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
    fn test_authentication_task_state_transitions() {
        let task = AuthenticationTask::new("test_xuid".to_string(), 60);

        // Set device code
        let code = MsaDeviceCode {
            user_code: "ABC123".to_string(),
            verification_uri: "https://microsoft.com/link".to_string(),
            device_code: "device_code_123".to_string(),
            interval: 5,
            expires_in: 900,
        };
        task.set_device_code(code.clone());
        assert!(matches!(task.state(), AuthTaskState::WaitingForUser(_)));

        // Set polling
        task.set_polling();
        assert!(matches!(task.state(), AuthTaskState::Polling));

        // Complete
        let result = AuthenticationResult {
            access_token: "token".to_string(),
            username: "player".to_string(),
            uuid: "uuid".to_string(),
            xuid: "xuid".to_string(),
        };
        task.complete(result);
        assert!(task.is_complete());
        assert!(task.get_result().is_some());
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
        };

        assert_eq!(code.user_code, "ABCD-1234");
        assert_eq!(code.verification_uri, "https://microsoft.com/link");
    }
}
