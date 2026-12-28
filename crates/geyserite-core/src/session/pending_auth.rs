//! Microsoft logins that players finish in a browser
//!
//! Ported from: org/geysermc/geyser/session/PendingMicrosoftAuthentication.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/PendingMicrosoftAuthentication.java
//!
//! A player may leave the game while they allow Geyser to use their Microsoft account, and is
//! logged in once they come back.
//!
//! The environment variable `GEYSER_MICROSOFT_LOGIN_THREADS` stands for the system property
//! `Geyser.MicrosoftLoginThreads`: how many players can log in at once. The others wait.

use std::collections::HashMap;
use std::future::Future;
use std::sync::{Arc, Weak};
use std::time::Duration;

use geyserite_minecraft_auth::{
    JavaAuthManager, MicrosoftAuthClient, MicrosoftAuthError, MsaDeviceCode, SCOPE_NO_OFFLINE_ACCESS,
    SCOPE_OFFLINE_ACCESS,
};
use parking_lot::Mutex;
use tokio::sync::Semaphore;
use tokio::task::AbortHandle;

use crate::geyser::Geyser;

const DEFAULT_LOGINS_AT_ONCE: usize = 16;

/// What came out of a login
pub type LoginResult = Result<JavaAuthManager, MicrosoftAuthError>;

/// The logins by the xuid of their player
pub struct PendingMicrosoftAuthentication {
    timeout: Duration,
    tasks: Mutex<HashMap<String, Arc<AuthenticationTask>>>,
    /// Every login needs a place, as it asks Microsoft again and again until the player is done
    places: Arc<Semaphore>,
}

impl PendingMicrosoftAuthentication {
    /// With a negative timeout, a login has failed as soon as the player has the code.
    pub fn new(timeout_seconds: i32) -> Self {
        let logins = std::env::var("GEYSER_MICROSOFT_LOGIN_THREADS").ok().and_then(|value| value.parse().ok());
        Self {
            timeout: Duration::from_secs(timeout_seconds.try_into().unwrap_or(0)),
            tasks: Mutex::default(),
            places: Arc::new(Semaphore::new(logins.unwrap_or(DEFAULT_LOGINS_AT_ONCE).max(1))),
        }
    }

    #[cfg(test)]
    pub(crate) fn timeout(&self) -> Duration {
        self.timeout
    }

    pub fn get_task(&self, xuid: &str) -> Option<Arc<AuthenticationTask>> {
        self.tasks.lock().get(xuid).cloned()
    }

    pub fn get_or_create_task(self: &Arc<Self>, xuid: &str) -> Arc<AuthenticationTask> {
        let new = || {
            Arc::new(AuthenticationTask {
                xuid: xuid.to_owned(),
                timeout: self.timeout,
                pending: Arc::downgrade(self),
                places: self.places.clone(),
                running: Mutex::default(),
                result: Mutex::default(),
            })
        };
        self.tasks.lock().entry(xuid.to_owned()).or_insert_with(new).clone()
    }
}

/// The login of one player
pub struct AuthenticationTask {
    xuid: String,
    timeout: Duration,
    pending: Weak<PendingMicrosoftAuthentication>,
    places: Arc<Semaphore>,
    running: Mutex<Option<AbortHandle>>,
    result: Mutex<Option<Arc<LoginResult>>>,
}

impl AuthenticationTask {
    /// What came out of the login, `None` while it isn't done
    pub fn result(&self) -> Option<Arc<LoginResult>> {
        self.result.lock().clone()
    }

    /// Ends a login that isn't done yet. Unlike in Java nobody is told, as that would disconnect a
    /// player who closed the window with the code to start over.
    pub fn reset_running_flow(&self) {
        let running = self.running.lock().take();
        if let Some(running) = running {
            running.abort();
        }
    }

    /// Forgets the login
    pub fn cleanup(&self) {
        let Some(pending) = self.pending.upgrade() else { return };
        let mut tasks = pending.tasks.lock();
        if tasks.get(&self.xuid).is_some_and(|task| std::ptr::eq(Arc::as_ptr(task), self)) {
            tasks.remove(&self.xuid);
        }
    }

    /// Starts a login. `on_code` gets what the player has to enter in the browser.
    pub fn perform_login_attempt(
        self: &Arc<Self>,
        offline_access: bool,
        on_code: impl FnOnce(&MsaDeviceCode) + Send + 'static,
        on_complete: impl FnOnce(&Arc<Self>) + Send + 'static,
    ) {
        self.run(log_in(offline_access, on_code, self.timeout), on_complete);
    }

    fn run(
        self: &Arc<Self>,
        login: impl Future<Output = LoginResult> + Send + 'static,
        on_complete: impl FnOnce(&Arc<Self>) + Send + 'static,
    ) {
        let task = self.clone();
        let running = tokio::spawn(async move {
            let place = task.places.acquire().await;
            tokio::time::sleep(Duration::from_secs(1)).await;
            let result = login.await;
            drop(place);
            *task.result.lock() = Some(Arc::new(result));
            on_complete(&task);
            // The player might never come back
            tokio::time::sleep(task.timeout).await;
            task.cleanup();
        });
        *self.running.lock() = Some(running.abort_handle());
    }
}

async fn log_in(offline_access: bool, on_code: impl FnOnce(&MsaDeviceCode), timeout: Duration) -> LoginResult {
    let scope = if offline_access { SCOPE_OFFLINE_ACCESS } else { SCOPE_NO_OFFLINE_ACCESS };
    let client = Arc::new(MicrosoftAuthClient::new(Geyser::oauth_config().with_scope(scope)));
    let msa_token = client.acquire_token(on_code, timeout).await?;
    let mut login = JavaAuthManager::new(client, msa_token);
    // So that they are there once the player joins
    login.get_minecraft_token().await?;
    login.get_minecraft_profile().await?;
    Ok(login)
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};

    use super::*;

    fn pending() -> Arc<PendingMicrosoftAuthentication> {
        Arc::new(PendingMicrosoftAuthentication::new(60))
    }

    #[test]
    fn a_player_who_comes_back_finds_their_login() {
        let pending = pending();
        let task = pending.get_or_create_task("1");
        assert!(Arc::ptr_eq(&task, &pending.get_or_create_task("1")));
        assert!(Arc::ptr_eq(&task, &pending.get_task("1").unwrap()));
        assert!(pending.get_task("2").is_none());

        task.cleanup();
        assert!(pending.get_task("1").is_none());
        // A forgotten login doesn't take the one that followed with it
        let next = pending.get_or_create_task("1");
        task.cleanup();
        assert!(Arc::ptr_eq(&next, &pending.get_task("1").unwrap()));
    }

    #[test]
    fn a_negative_timeout_is_over_at_once() {
        assert_eq!(PendingMicrosoftAuthentication::new(-1).timeout(), Duration::ZERO);
        assert_eq!(PendingMicrosoftAuthentication::new(7).timeout(), Duration::from_secs(7));
    }

    #[tokio::test(start_paused = true)]
    async fn the_result_is_kept_until_the_timeout() {
        let pending = pending();
        let task = pending.get_or_create_task("1");
        let completed = Arc::new(AtomicU32::new(0));
        let counter = completed.clone();
        task.run(async { Err(MicrosoftAuthError::Timeout) }, move |task| {
            assert!(task.result().is_some());
            counter.fetch_add(1, Ordering::Relaxed);
        });
        assert!(task.result().is_none());

        tokio::time::sleep(Duration::from_secs(2)).await;
        assert_eq!(completed.load(Ordering::Relaxed), 1);
        assert!(matches!(*task.result().unwrap(), Err(MicrosoftAuthError::Timeout)));
        assert!(pending.get_task("1").is_some());

        tokio::time::sleep(Duration::from_secs(60)).await;
        assert!(pending.get_task("1").is_none());
    }

    #[tokio::test(start_paused = true)]
    async fn a_login_waits_until_another_one_ends() {
        let pending = pending();
        let login = |xuid: usize| {
            let task = pending.get_or_create_task(&xuid.to_string());
            task.run(std::future::pending(), |_| {});
            task
        };
        let running: Vec<_> = (0..DEFAULT_LOGINS_AT_ONCE).map(login).collect();
        tokio::time::sleep(Duration::from_secs(5)).await;
        let waiting = pending.get_or_create_task("waiting");
        waiting.run(async { Err(MicrosoftAuthError::Timeout) }, |_| {});
        tokio::time::sleep(Duration::from_secs(5)).await;
        assert!(waiting.result().is_none());
        running[3].reset_running_flow();
        tokio::time::sleep(Duration::from_secs(5)).await;
        assert!(waiting.result().is_some());
    }

    #[tokio::test(start_paused = true)]
    async fn an_ended_login_tells_nobody() {
        let task = pending().get_or_create_task("1");
        task.run(async { Err(MicrosoftAuthError::Timeout) }, |_| panic!("the login was ended"));
        task.reset_running_flow();
        tokio::time::sleep(Duration::from_secs(5)).await;
        assert!(task.result().is_none());
    }
}
