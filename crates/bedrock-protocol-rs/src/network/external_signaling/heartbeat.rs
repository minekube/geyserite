//! Telling the provider that this host is there and how players reach it.
//!
//! Ported from: org/cloudburstmc/netty/signaling/ProviderClient.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/external-signaling/src/main/java/org/cloudburstmc/netty/signaling/ProviderClient.java

use std::collections::HashSet;
use std::time::Duration;

use serde_json::{json, Value};
use tokio::time::Instant;

use super::client::{Observation, Provider, PublishedEndpoints};
use super::connectivity::parse_checks;
use super::contract::{extensions, whole, CheckInSchedule, ListedStatus};
use super::diagnostics::{Policy, Target};
use super::exchange::{new_intent, Call, PENDING};
use super::failure::Failure;
use super::helper::Authority;
use super::log::Operation;
use super::profile::{candidates_json, CandidateKind, HostProfile, HostProfileSnapshot, Stale, MAX_CANDIDATES};
use super::registration::{extension, CONNECTIVITY_EXTENSION};
use super::unix_millis;

/// How long the provider may ask for help or check this host after one heartbeat.
const AUTHORITY: Duration = Duration::from_secs(300);
/// The most requests one heartbeat takes. A new key or new endpoints need another one.
const MAX_EXCHANGES: usize = 3;

pub(super) struct CheckIns {
    /// How often to be heard from, as long as the provider does not say so each time.
    pub interval: Duration,
    /// Whether it does.
    scheduled: bool,
    next: Instant,
    /// The earliest time for another one because something changed.
    next_update: Instant,
    failures: u32,
    /// The provider's name for the profile it has.
    revision: Option<String>,
    profile: Option<HostProfile>,
    /// The key of that profile, which is the one the provider seals with.
    published_key: Option<String>,
    /// Which set of endpoints the provider has.
    published_version: Option<u64>,
    /// Whether what never changes was said once.
    introduced: bool,
    reported: Option<(Option<ListedStatus>, u32)>,
    checks: Option<AllowedChecks>,
}

/// What the provider may check right now.
struct AllowedChecks {
    snapshot: HostProfileSnapshot,
    deadline: Instant,
}

impl CheckIns {
    pub fn new() -> Self {
        let now = Instant::now();
        Self {
            interval: Duration::from_secs(10),
            scheduled: false,
            next: now,
            next_update: now,
            failures: 0,
            revision: None,
            profile: None,
            published_key: None,
            published_version: None,
            introduced: false,
            reported: None,
            checks: None,
        }
    }

    /// No sooner than half the time that is left, and a minute before the end at most.
    fn renew_before(&mut self, deadline: Instant, earliest: Instant) {
        let left = deadline.saturating_duration_since(Instant::now());
        self.next = self.next.min(earliest.max(deadline - Duration::from_secs(60).min(left / 5)));
    }
}

impl Provider {
    /// Sends a heartbeat if it is time for one.
    pub async fn check_in(&mut self) {
        let is_due = Instant::now() >= self.check_ins.next || self.endpoints_changed() || self.status_changed();
        if is_due {
            if let Err(failure) = self.heartbeat().await {
                self.heartbeat_failed(&failure);
            }
        }
    }

    fn heartbeat_failed(&mut self, failure: &Failure) {
        if self.relinquished {
            return; // Why was said already
        }
        self.check_ins.failures += 1;
        self.check_ins.next = Instant::now() + failure.backoff(self.check_ins.failures);
        self.check_ins.next_update = self.check_ins.next;
        self.log.failed(Operation::Status, &failure.to_string());
    }

    fn status_changed(&self) -> bool {
        if !self.check_ins.scheduled || Instant::now() < self.check_ins.next_update {
            return false;
        }
        let Observation { status, players } = (self.observe)();
        self.check_ins.reported.as_ref() != Some(&(status.ok(), players))
    }

    fn endpoints_changed(&self) -> bool {
        !self.draining
            && Instant::now() >= self.check_ins.next_update
            && self.check_ins.published_version.is_some_and(|published| published != self.announcer.version())
    }

    pub async fn heartbeat(&mut self) -> Result<(), Failure> {
        if self.state.contains_key(PENDING) {
            self.recover_operation().await?;
        }
        for _ in 0..MAX_EXCHANGES {
            match self.exchange_heartbeat().await {
                Ok(false) => {
                    self.log.recovered(Operation::Status);
                    return Ok(());
                }
                Ok(true) => {}
                Err(Failure::Moved) => {
                    self.unpublish();
                    if self.state.contains_key(PENDING) {
                        break; // The next one recovers first
                    }
                }
                Err(failure) => return Err(failure),
            }
        }
        self.check_ins.next = Instant::now() + Duration::from_secs(1);
        Ok(())
    }

    /// After an operation nobody knows the outcome of, the registration is recovered before anything
    /// else is signed.
    async fn recover_operation(&mut self) -> Result<(), Failure> {
        self.shared.authority.set(None);
        self.withdraw_checks();
        self.socket = None;
        self.recover_registration().await?;
        self.clear_pending().await?;
        self.set_up_socket();
        self.unpublish();
        self.install_keys().await
    }

    /// Sends one heartbeat and does what the answer says. Returns whether another one has to follow.
    async fn exchange_heartbeat(&mut self) -> Result<bool, Failure> {
        let mut snapshot = match self.capture_profile() {
            Ok(snapshot) => snapshot,
            Err(failure) => {
                self.withdraw_checks();
                return Err(failure);
            }
        };
        let is_checked = snapshot.as_ref().is_some_and(|snapshot| self.can_be_checked(snapshot));
        if !is_checked {
            self.withdraw_checks();
        }
        let checks_advertised = snapshot.as_ref().is_some_and(|snapshot| self.allows_checks_of(snapshot));
        let Observation { status, players } = (self.observe)();
        let status = match status {
            Ok(status) => {
                self.log.recovered(Operation::ServerStatus);
                Some(status)
            }
            Err(reason) => {
                self.log.failed(Operation::ServerStatus, &reason);
                None
            }
        };
        let body = self.describe(snapshot.as_ref(), checks_advertised, status.as_ref(), players);
        extensions(&body)?;
        let sent = Instant::now();
        let sent_at = unix_millis();
        let call = Call::post("heartbeat", &body).signed_as(new_intent()).about(snapshot.as_ref());
        let response = self.exchange(call).await?;
        self.check_ins.failures = 0;
        extensions(&response)?;

        // The provider heard everything, but old endpoints give it no say
        let mut again = false;
        match snapshot.as_ref().map_or(Ok(()), HostProfileSnapshot::require_current) {
            Ok(()) => {}
            Err(stale) => {
                self.unpublish();
                if stale == Stale::Closed {
                    return Err(stale.into());
                }
                snapshot = None;
                again = true;
            }
        }
        self.renew_authority(snapshot.as_ref(), sent, sent_at);
        again |= self.acknowledge_profile(body.get("hostProfile").is_some(), snapshot.as_ref(), &response).await?;
        again |= self.take_keys(&response).await?;

        let schedule = CheckInSchedule::parse(&response)?;
        let check_ins = &mut self.check_ins;
        check_ins.scheduled = schedule.is_some();
        check_ins.next = sent + schedule.map_or(check_ins.interval, |schedule| schedule.after);
        check_ins.next_update =
            Instant::now() + schedule.map_or(check_ins.interval, |schedule| schedule.min_update_interval);
        check_ins.reported = Some((status, players));
        check_ins.introduced = true;
        self.operator_action_offered = response["operatorActionAvailable"] == true;
        self.last_response = response;

        let Some(snapshot) = snapshot else {
            return Ok(again);
        };
        self.check_ins.published_version = Some(snapshot.taken.publication);
        self.connectivity.published(&snapshot);
        if is_checked {
            let lease = schedule.map(|schedule| schedule.lease);
            let deadline = self.allow_checks(&snapshot, sent, lease)?;
            again |= !checks_advertised;
            let earliest = self.check_ins.next_update;
            self.check_ins.renew_before(deadline, earliest);
        }
        if let Some(authority) = self.shared.authority.current() {
            self.check_ins.renew_before(authority.deadline, Instant::now());
        }
        self.read_check_results(&snapshot);
        snapshot.require_current()?;
        if self.config.finding.assisted {
            let latest = self.announcer.snapshot()?;
            latest.require_current()?;
            again |= self.should_assist(&latest) != self.assisting;
        }
        Ok(again)
    }

    /// What to tell the provider about reaching this host. `None` while nobody can get in.
    fn capture_profile(&mut self) -> Result<Option<HostProfileSnapshot>, Failure> {
        if self.installed_keys.is_empty() || self.draining {
            return Ok(None);
        }
        let mut snapshot = self.announcer.snapshot()?;
        snapshot.require_current()?;
        let assisting = self.should_assist(&snapshot);
        if assisting != self.assisting {
            self.assisting = assisting;
            self.shared.authority.set(None);
            self.check_ins.profile = None;
            self.set_up_socket(); // Which says whether this host helps when it opens
        }
        snapshot.profile.assisted_families = assisting.then(|| snapshot.assistable.clone());
        Ok(Some(snapshot))
    }

    fn should_assist(&self, snapshot: &HostProfileSnapshot) -> bool {
        self.has_socket() && !snapshot.assistable.is_empty()
    }

    fn describe(
        &self,
        snapshot: Option<&HostProfileSnapshot>,
        checks_advertised: bool,
        status: Option<&ListedStatus>,
        players: u32,
    ) -> Value {
        let mut body = json!({
            "acceptingPlayers": snapshot.is_some(),
            "capacity": self.config.capacity,
            "connectedPlayers": {"count": players, "sampledAt": unix_millis()}
        });
        let check_ins = &self.check_ins;
        let profile = snapshot.map(|snapshot| &snapshot.profile);
        let is_new = profile.is_some_and(|profile| check_ins.profile.as_ref() != Some(profile));
        if let Some(profile) = profile.filter(|_| is_new) {
            body["hostProfile"] = profile.to_json();
        } else if let Some(revision) = &check_ins.revision {
            body["hostProfileRevision"] = revision.as_str().into();
        }
        // The provider only seals with another key together with a profile that names it
        let newest = self.installed_keys.last().map(|key| &key.id);
        if newest.is_some() && (is_new || newest == check_ins.published_key.as_ref()) {
            body["installedAdmissionKeyIds"] = self.installed_keys.iter().map(|key| key.id.as_str()).collect();
        }
        if let Some(request) = self.state.get("keyRequestId") {
            body["admissionKeyRequestId"] = request.clone();
        }
        if let Some(snapshot) = snapshot {
            body["extensions"] = json!({CONNECTIVITY_EXTENSION: {
                "version": 1,
                "critical": false,
                "data": self.describe_connectivity(snapshot, checks_advertised)
            }});
        }
        if is_new || !check_ins.introduced {
            body["gameOutcomes"] = "available".into();
            body["software"] = self.config.software.to_json();
            // Null clears one that was declared before
            body["location"] = self.config.location.as_ref().map_or(Value::Null, super::settings::Location::to_json);
            body["bedrockProtocols"] = self.config.bedrock_protocols.to_json();
        }
        if let Some(status) = status {
            body["serverStatus"] = status.to_json();
        }
        body
    }

    fn describe_connectivity(&self, snapshot: &HostProfileSnapshot, checks_advertised: bool) -> Value {
        let candidates = &snapshot.profile.candidates;
        let method = if candidates.iter().any(|candidate| candidate.kind == CandidateKind::Reflexive) {
            "warm_stun"
        } else if self.config.configured.is_empty() {
            "discovered"
        } else {
            "defined"
        };
        let mut data = json!({
            "diagnostics": checks_advertised,
            "candidateRevision": snapshot.taken.candidates,
            "method": method
        });
        if snapshot.probe_candidates != *candidates {
            data["probeCandidates"] = candidates_json(&snapshot.probe_candidates);
        }
        data
    }

    /// Lets the provider ask for help with the players it sends to these endpoints.
    fn renew_authority(&mut self, snapshot: Option<&HostProfileSnapshot>, sent: Instant, sent_at: u64) {
        let snapshot = snapshot.filter(|_| self.assisting && self.used_socket);
        self.shared.authority.set(snapshot.map(|snapshot| Authority {
            instance_id: self.registration("instanceId").to_owned(),
            generation: self.saved_number("generation"),
            snapshot: snapshot.clone(),
            deadline: sent + AUTHORITY,
            expires_at: sent_at + AUTHORITY.as_millis() as u64,
        }));
    }

    /// Notes which profile the provider has. Returns whether it needs it again.
    async fn acknowledge_profile(
        &mut self,
        sent: bool,
        snapshot: Option<&HostProfileSnapshot>,
        response: &Value,
    ) -> Result<bool, Failure> {
        let revision = response["hostProfileRevision"].as_str();
        if sent {
            let revision = revision.ok_or("Profile acknowledgement missing")?;
            self.check_ins.published_key = self.installed_keys.last().map(|key| key.id.clone());
            if let Some(HostProfileSnapshot { profile, .. }) = snapshot {
                self.check_ins.revision = Some(revision.to_owned());
                self.check_ins.profile = Some(profile.clone());
                self.state.insert("profilePublishedAt".to_owned(), unix_millis().into());
                self.save().await?;
                self.shared.set_published(Some(PublishedEndpoints::of(profile)));
            }
        } else if self.check_ins.revision.is_some() && self.check_ins.revision.as_deref() != revision {
            self.check_ins.revision = None;
            self.check_ins.profile = None;
            self.shared.set_published(None);
            return Ok(snapshot.is_some());
        }
        Ok(false)
    }

    /// Takes in new keys and when old ones retire. Returns whether the provider has to hear of it.
    async fn take_keys(&mut self, response: &Value) -> Result<bool, Failure> {
        let mut again = false;
        let answered = response["admissionKeyRequest"]["id"].as_str();
        let is_answer = answered.is_some() && self.state.get("keyRequestId").and_then(Value::as_str) == answered;
        if let Some(key) = response.get("admissionKey") {
            if !is_answer || key["keyId"] != response["admissionKeyRequest"]["keyId"] {
                return Err("Unbound admission key response".into());
            }
            self.delivered_key = Some(key.clone());
            let request = self.state.remove("keyRequestId").expect("it was just compared");
            if let Err(failure) = self.install_keys().await {
                // A key that cannot be used must not come back
                self.delivered_key = None;
                self.state.insert("keyRequestId".to_owned(), request);
                return Err(failure);
            }
            self.check_ins.profile = None;
            again = true;
        } else if is_answer {
            // The provider sent the key already, and only once, but it got lost
            self.state.insert("keyRequestId".to_owned(), new_intent().into());
            self.save().await?;
            again = true;
        }

        let retirements = response["admissionKeyRetirements"].as_array().filter(|retirements| !retirements.is_empty());
        let Some(retirements) = retirements else {
            return Ok(again);
        };
        let keys = self.state.get_mut("ticketKeys").and_then(Value::as_array_mut);
        for key in keys.into_iter().flatten() {
            let id = key["keyId"].clone();
            for retirement in retirements.iter().filter(|retirement| retirement["keyId"] == id) {
                // Never later than was said once
                let known = if key.get("retireAfter").is_some() { whole(key, "retireAfter")? } else { u64::MAX };
                key["retireAfter"] = known.min(whole(retirement, "retireAfter")?).into();
            }
        }
        self.save().await?;
        self.install_keys().await?;
        Ok(again)
    }

    fn can_be_checked(&self, snapshot: &HostProfileSnapshot) -> bool {
        let targets = snapshot.probe_candidates.len();
        let assisted = self.config.finding.assisted && !snapshot.assistable.is_empty();
        self.config.connection_checks && targets <= MAX_CANDIDATES && (targets > 0 || assisted)
    }

    /// Whether the checks that are allowed now are of these endpoints.
    fn allows_checks_of(&self, snapshot: &HostProfileSnapshot) -> bool {
        self.check_ins.checks.as_ref().is_some_and(|allowed| {
            Instant::now() < allowed.deadline
                && allowed.snapshot.taken.candidates == snapshot.taken.candidates
                && allowed.snapshot.require_current().is_ok()
                && allowed.snapshot.profile.assisted_families == snapshot.profile.assisted_families
        })
    }

    /// Returns until when the checks are allowed.
    fn allow_checks(
        &mut self,
        snapshot: &HostProfileSnapshot,
        sent: Instant,
        lease: Option<Duration>,
    ) -> Result<Instant, Failure> {
        self.withdraw_checks();
        snapshot.require_current()?;
        let now = Instant::now();
        let deadline = lease.map_or(now + AUTHORITY, |lease| (sent + lease).min(now + AUTHORITY));
        if deadline <= now {
            return Err("Diagnostic heartbeat lease expired".into());
        }
        let endpoints = snapshot.probe_candidates.iter().map(|candidate| Target::Endpoint(candidate.endpoint));
        let families = snapshot.assistable.iter().filter(|_| self.config.finding.assisted);
        let targets: HashSet<Target> = endpoints.chain(families.map(|family| Target::Assisted(*family))).collect();
        self.host.diagnostics.allow(Policy {
            instance_id: self.registration("instanceId").to_owned(),
            generation: self.saved_number("generation"),
            targets,
            candidates: snapshot.taken.candidates,
            versions: snapshot.versions.clone(),
            expires_at: unix_millis() + (deadline - now).as_millis() as u64,
        });
        self.check_ins.checks = Some(AllowedChecks { snapshot: snapshot.clone(), deadline });
        Ok(deadline)
    }

    pub(super) fn withdraw_checks(&mut self) {
        self.check_ins.checks = None;
        self.host.diagnostics.withdraw();
    }

    /// The results are a bonus. Without them the heartbeat still counts.
    fn read_check_results(&mut self, snapshot: &HostProfileSnapshot) {
        let revision = snapshot.taken.candidates;
        let Some(data) = extension(&self.last_response, CONNECTIVITY_EXTENSION) else {
            return;
        };
        match parse_checks(data, revision) {
            Ok(None) => {}
            Ok(Some(checks)) => {
                self.announcer.report_checks(revision, checks.clone());
                self.connectivity.checked(snapshot, checks);
                self.log.recovered(Operation::Connectivity);
            }
            Err(reason) => self.log.failed(Operation::Connectivity, &reason),
        }
    }

    /// The provider has nothing anymore that it may send players to.
    pub(super) fn unpublish(&mut self) {
        self.check_ins.profile = None;
        self.check_ins.revision = None;
        self.shared.set_published(None);
        self.shared.authority.set(None);
        self.withdraw_checks();
    }

    /// Lets nobody in anymore, and tells the provider so.
    pub(super) async fn drain(&mut self) -> Result<(), Failure> {
        self.shared.set_published(None);
        self.withdraw_checks();
        self.announcer.drain();
        self.draining = true;
        self.heartbeat().await?;
        // The host may stop next, so the reports do not wait
        if let Err(failure) = self.send_all_outcomes().await {
            self.log.failed(Operation::Events, &failure.to_string());
        }
        Ok(())
    }
}
