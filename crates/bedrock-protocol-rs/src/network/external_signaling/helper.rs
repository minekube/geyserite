//! Helping players connect for as long as the provider may ask for it.
//!
//! Ported from: org/cloudburstmc/netty/signaling/ProviderClient.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/external-signaling/src/main/java/org/cloudburstmc/netty/signaling/ProviderClient.java

use std::sync::{Arc, Mutex, PoisonError};

use tokio::time::Instant;
use tracing::debug;

use super::announcer::Announcer;
use super::assisted::{assist, IsCurrent};
use super::control::AssistedJoin;
use super::host::Host;
use super::log::{LogSink, ProviderLog};
use super::profile::HostProfileSnapshot;
use super::unix_millis;

/// The answer to an offer, and whether what it was given for still holds.
pub(super) type Help = Result<(String, IsCurrent), String>;

/// What the provider acknowledged last, on which it may ask for help.
pub(super) struct Authority {
    pub instance_id: String,
    pub generation: u64,
    pub snapshot: HostProfileSnapshot,
    pub deadline: Instant,
    /// The same in milliseconds since 1970.
    pub expires_at: u64,
}

impl Authority {
    fn covers(&self, join: &AssistedJoin) -> bool {
        let profile = &self.snapshot.profile;
        (&self.instance_id, self.generation) == (&join.instance_id, join.generation)
            && Instant::now() < self.deadline
            && unix_millis() < self.expires_at
            && join.expires_at <= self.expires_at
            && self.snapshot.require_current().is_ok()
            && profile.incarnation == join.incarnation
            && profile.admission_key_id == join.key_id
            && profile.dtls_fingerprint.eq_ignore_ascii_case(&join.host_fingerprint)
    }
}

/// `None` while the provider has no say.
#[derive(Clone, Default)]
pub(super) struct SharedAuthority(Arc<Mutex<Option<Arc<Authority>>>>);

impl SharedAuthority {
    pub fn set(&self, authority: Option<Authority>) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = authority.map(Arc::new);
    }

    pub fn current(&self) -> Option<Arc<Authority>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

pub(super) struct Helper {
    pub host: Arc<Host>,
    pub announcer: Arc<Announcer>,
    pub authority: SharedAuthority,
    pub sink: LogSink,
}

impl Helper {
    pub async fn help(&self, join: &AssistedJoin) -> Help {
        let given = self.authority.current().ok_or("Assisted authority unavailable")?;
        let is_current: IsCurrent = Arc::new({
            let (host, authority, join) = (self.host.clone(), self.authority.clone(), join.clone());
            move || {
                // Renewed meanwhile it still counts, but not for another registration
                let same = authority
                    .current()
                    .is_some_and(|now| (&now.instance_id, now.generation) == (&given.instance_id, given.generation));
                same && given.covers(&join)
                    && host.is_serving()
                    && host.keys.holds(&join.key_id, unix_millis(), join.expires_at)
            }
        });
        if !is_current() {
            return Err("Assisted binding mismatch".to_owned());
        }
        let help = self.announcer.assistance();
        let answer = if join.is_diagnostic() {
            self.host.assist_check(join, &help, is_current.clone()).await?
        } else {
            assist(&self.host, join, &help, is_current.clone()).await?
        };
        Ok((answer, is_current))
    }

    /// Says that a player or a check of the provider could not be helped.
    pub fn failed(&self, join: &AssistedJoin, reason: &str) {
        debug!("Could not help with an assisted join ({}): {reason}", join.id);
        ProviderLog::new(self.sink.clone()).assisted_join_failed(join.is_diagnostic());
    }
}
