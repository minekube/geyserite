//! Becoming known to a provider, and becoming the same host again after a restart.
//!
//! Ported from: org/cloudburstmc/netty/signaling/ProviderClient.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/external-signaling/src/main/java/org/cloudburstmc/netty/signaling/ProviderClient.java

use std::time::Duration;

use serde_json::{json, Map, Value};

use super::admission::AdmissionKey;
use super::client::{Provider, Registration};
use super::contract::{extensions, require, text, whole, CHALLENGE, DISCOVERY, REGISTRATION};
use super::crypto::{
    context_digest, digest, meets_difficulty, proof, rotation, MachineKey, MAX_DIFFICULTY, PROTOCOL, SIGNATURE,
};
use super::exchange::{new_intent, Call, PENDING};
use super::failure::Failure;
use super::helper::Helper;
use super::operator::OperatorAction;
use super::unix_millis;
use super::websocket::Socket;
use crate::network::nethernet::HostPort;

pub(super) const CONNECTIVITY_EXTENSION: &str = "dev.opencollab.nxs.connectivity";
const WEBSOCKET_EXTENSION: &str = "dev.opencollab.nxs.websocket";
const ANONYMOUS: &str = "anonymous-proof-of-work";
const BEARER: &str = "bearer-token";
const RECOVERY_REQUIRED: &str = "recovery_required";
/// Keys a provider may have in use at once.
const MAX_KEYS: usize = 8;

/// What a document says in version 1 of an extension.
pub(super) fn extension<'a>(document: &'a Value, namespace: &str) -> Option<&'a Value> {
    let extension = &document["extensions"][namespace];
    (extension["version"] == 1).then_some(&extension["data"])
}

/// The STUN servers a provider names for this host to find its public address with.
fn stun_servers(discovery: &Value) -> Result<Vec<HostPort>, String> {
    let invalid = || "Invalid provider STUN discovery".to_owned();
    let Some(listed) = extension(discovery, CONNECTIVITY_EXTENSION).and_then(|data| data.get("stunServers")) else {
        return Ok(Vec::new());
    };
    let listed = listed.as_array().filter(|servers| servers.len() <= 2).ok_or_else(invalid)?;
    let read = |server: &Value| {
        let port = u16::try_from(whole(server, "port").ok()?).ok()?;
        HostPort::new(server["host"].as_str()?, port)
    };
    listed.iter().map(|server| read(server).ok_or_else(invalid)).collect()
}

fn list_has(list: &Value, value: &str) -> bool {
    list.as_array().is_some_and(|list| list.iter().any(|entry| entry == value))
}

impl Provider {
    /// Reads what the provider can do, recovers the saved registration or registers, and says for the
    /// first time where players reach this host.
    pub async fn register(&mut self) -> Result<Registration, Failure> {
        self.discover().await?;
        self.load_state().await?;
        if self.state.contains_key("registration") && !self.recover_registration().await? {
            self.log.registration_lost(self.registration("instanceId"));
            self.state = Map::new();
            self.outcomes.forget();
            self.load_machine_key().await?;
        }
        if !self.state.contains_key("registration") {
            self.enroll().await?;
        }
        if self.registration("provider") != self.config.origin {
            return Err("Registration audience changed".into());
        }

        // Each recovery or registration starts a new generation, whose operations count from zero
        self.state.insert("protocol".to_owned(), PROTOCOL.into());
        for outdated in ["cursor", "pendingAdmissions", PENDING] {
            self.state.remove(outdated);
        }
        self.save().await?;
        self.install_keys().await?;
        self.started = true;
        self.heartbeat().await?;
        Ok(self.registered())
    }

    fn registered(&self) -> Registration {
        let public_address = Some(self.registration("publicAddress")).filter(|address| !address.is_empty());
        Registration {
            instance_id: self.registration("instanceId").to_owned(),
            generation: self.saved_number("generation"),
            public_address: public_address.map(str::to_owned),
        }
    }

    async fn discover(&mut self) -> Result<(), Failure> {
        let discovery = self.exchange(Call::get("/.well-known/nethernet-external-signaling")).await?;
        require(&discovery, DISCOVERY)?;
        extensions(&discovery)?;
        if discovery["provider"] != self.config.origin {
            return Err("Discovery provider mismatch".into());
        }
        for (field, needed) in [("protocols", PROTOCOL), ("signatures", SIGNATURE)] {
            if !list_has(&discovery[field], needed) {
                return Err(format!("Unsupported required provider capability: {field}").into());
            }
        }
        if !list_has(&discovery["authorization"]["schemes"], self.authorization_scheme()) {
            return Err("Unsupported provider authorization".into());
        }
        let interval = whole(&discovery["limits"], "heartbeatIntervalMs")?;
        if !(1000..=30_000).contains(&interval) {
            return Err("Unsupported heartbeat interval".into());
        }
        self.check_ins.interval = Duration::from_millis(interval);
        self.announcer.use_stun_servers(&stun_servers(&discovery)?).await;
        self.discovery = discovery;
        self.set_up_socket();
        Ok(())
    }

    /// Whether this host uses a live connection and the provider has one.
    pub(super) fn has_socket(&self) -> bool {
        self.config.finding.assisted && extension(&self.discovery, WEBSOCKET_EXTENSION).is_some()
    }

    /// Drops the live connection. The next operation opens a new one.
    pub(super) fn set_up_socket(&mut self) {
        self.socket = self.has_socket().then(|| {
            let helper = Helper {
                host: self.host.clone(),
                announcer: self.announcer.clone(),
                authority: self.shared.authority.clone(),
                sink: self.sink.clone(),
            };
            Socket::new(&self.config.origin, helper)
        });
    }

    fn authorization_scheme(&self) -> &'static str {
        if self.config.token.is_some() {
            BEARER
        } else {
            ANONYMOUS
        }
    }

    async fn load_state(&mut self) -> Result<(), Failure> {
        let store = self.store.clone();
        let read = tokio::task::spawn_blocking(move || store.read()).await;
        self.state = read
            .map_err(std::io::Error::other)
            .flatten()
            .map_err(|error| format!("Could not read the signaling state: {error}"))?;
        if self.state.get("provider").is_some_and(|provider| *provider != self.config.origin) {
            return Err("State belongs to another provider; use a separate directory".into());
        }
        self.load_machine_key().await
    }

    /// A new host gets a new key.
    async fn load_machine_key(&mut self) -> Result<(), Failure> {
        if let Some(saved) = self.state.get("privateKey") {
            self.key = MachineKey::from_text(saved.as_str().unwrap_or_default())?;
            return Ok(());
        }
        self.key = MachineKey::generate();
        self.state.insert("provider".to_owned(), self.config.origin.as_str().into());
        self.state.insert("privateKey".to_owned(), self.key.to_text().into());
        self.state.insert("publicKeyJwk".to_owned(), self.key.public_jwk());
        self.save().await
    }

    /// `false` when the provider does not know the saved registration anymore.
    pub(super) async fn recover_registration(&mut self) -> Result<bool, Failure> {
        let id = self.registration("registrationId").to_owned();
        self.recover(&id, true).await
    }

    /// Recovers by the id of the registration, or of the challenge that led to it if the answer to
    /// that got lost. The answer to a recovery can get lost as well, so that is tried twice.
    async fn recover(&mut self, id: &str, by_registration: bool) -> Result<bool, Failure> {
        let request = json!({"registrationId": id, "protocol": PROTOCOL});
        let mut again = true;
        loop {
            let challenge = match self.exchange(Call::post("register", &request)).await {
                Err(failure) if failure.has_code("recovery_unavailable") => return Ok(false),
                challenge => challenge?,
            };
            match self.complete_recovery(&challenge, by_registration.then_some(id)).await {
                Err(failure) if again && failure.has_code(RECOVERY_REQUIRED) => again = false,
                recovered => return recovered.map(|()| true),
            }
        }
    }

    /// `registration` is the saved id, unless the answer that had it got lost.
    async fn complete_recovery(&mut self, challenge: &Value, registration: Option<&str>) -> Result<(), Failure> {
        const UNBOUND: &str = "Unbound recovery challenge";
        self.require_bound(challenge, UNBOUND)?;
        let context = &challenge["context"];
        let bound = context["registrationId"].as_str().unwrap_or_default();
        if context["mode"] != "recover"
            || bound.is_empty()
            || registration.is_some_and(|registration| registration != bound)
            || whole(challenge, "expiresAt")? <= unix_millis()
            || whole(&challenge["pow"], "difficulty")? != 0
        {
            return Err(UNBOUND.into());
        }
        let replacement = match self.state.get("pendingPrivateKey").and_then(Value::as_str) {
            Some(key) => Some(MachineKey::from_text(key)?).filter(|key| challenge["thumbprint"] == key.thumbprint()),
            None => None,
        };
        let key = replacement.as_ref().unwrap_or(&self.key);
        if challenge["thumbprint"] != key.thumbprint() {
            return Err("Recovery key does not match durable state".into());
        }
        let completion = completion(challenge, "0", &new_intent(), key);
        let mut recovered = self.exchange(Call::post("complete", &completion)).await?;
        self.require_registration(&recovered)?;
        if recovered["registrationId"] != bound {
            return Err("Recovered registration changed".into());
        }
        if let Some(saved) = self.state.get("registration") {
            if ["instanceId", "registrationId"].iter().any(|field| saved[field] != recovered[field]) {
                return Err("Recovered instance identity changed".into());
            }
        }
        let members = recovered.as_object_mut().expect("answers are objects");
        members.remove("admissionKey");
        members.remove("operatorAction");
        self.adopt(recovered)?;
        self.state.entry("ticketKeys").or_insert_with(|| json!([]));
        if let Some(replacement) = replacement {
            self.use_replacement_key(replacement);
        }
        self.save().await
    }

    /// Puts a registration into the saved state.
    fn adopt(&mut self, mut registration: Value) -> Result<(), Failure> {
        extensions(&registration)?;
        registration.as_object_mut().expect("answers are objects").remove("extensions");
        self.state.insert("generation".to_owned(), whole(&registration, "leaseGeneration")?.into());
        self.state.insert("sequence".to_owned(), 0.into());
        self.state.insert("registration".to_owned(), registration);
        self.state.remove("challenge");
        Ok(())
    }

    fn use_replacement_key(&mut self, replacement: MachineKey) {
        for (pending, name) in [("pendingPrivateKey", "privateKey"), ("pendingPublicKeyJwk", "publicKeyJwk")] {
            if let Some(value) = self.state.remove(pending) {
                self.state.insert(name.to_owned(), value);
            }
        }
        self.key = replacement;
    }

    async fn enroll(&mut self) -> Result<(), Failure> {
        let mut challenge = None;
        if let Some(saved) = self.state.get("challenge").cloned() {
            if self.recover(text(&saved, "challengeId")?, false).await? {
                return Ok(());
            }
            // Nothing was created, so the same challenge can still be answered
            challenge =
                Some(saved).filter(|saved| whole(saved, "expiresAt").is_ok_and(|expiry| expiry > unix_millis()));
        }
        let challenge = match challenge {
            Some(challenge) => challenge,
            None => {
                let mut request = json!({"protocol": PROTOCOL, "publicKeyJwk": self.key.public_jwk()});
                if let Some(label) = &self.config.label {
                    request["label"] = label.as_str().into();
                }
                let call = Call::post("register", &request).authorized(self.config.token.clone());
                let challenge = self.exchange(call).await?;
                self.state.insert("challenge".to_owned(), challenge.clone());
                self.save().await?;
                challenge
            }
        };
        self.require_bound(&challenge, "Unbound registration challenge")?;
        if challenge["thumbprint"] != self.key.thumbprint() {
            return Err("Unbound registration challenge".into());
        }
        // Without a token a host only ever becomes a service of its own
        let has_token = self.config.token.is_some();
        let mode = &challenge["context"]["mode"];
        if mode != "new-service" && !(has_token && mode == "attach-instance") {
            return Err("Challenge registration context changed".into());
        }
        let authorization = challenge.get("authorization");
        if authorization.is_some_and(|authorization| authorization["scheme"] != self.authorization_scheme()) {
            return Err("Challenge authorization changed".into());
        }
        let has_reference = authorization
            .and_then(|authorization| authorization["reference"].as_str())
            .is_some_and(|reference| !reference.trim().is_empty());
        if has_token && !has_reference {
            return Err("Bearer challenge omitted its authority reference".into());
        }
        let difficulty = whole(&challenge["pow"], "difficulty")?;
        if difficulty > MAX_DIFFICULTY {
            return Err("Unsupported proof of work".into());
        }
        if has_token && difficulty != 0 {
            return Err("Bearer-authorized registration unexpectedly requires proof of work".into());
        }

        let intent = new_intent();
        let deadline = whole(&challenge, "expiresAt")?;
        let solving = {
            let (challenge, intent) = (challenge.clone(), intent.clone());
            move || {
                (0u64..)
                    .take_while(|_| unix_millis() < deadline)
                    .map(|nonce| nonce.to_string())
                    .find(|nonce| meets_difficulty(&digest(&proof(&challenge, nonce, &intent)), difficulty))
            }
        };
        let nonce = tokio::task::spawn_blocking(solving).await.ok().flatten();
        let nonce = nonce.ok_or("Challenge expired before proof completed")?;
        let completion = completion(&challenge, &nonce, &intent, &self.key);
        let mut registration = match self.exchange(Call::post("complete", &completion)).await {
            Err(failure) if failure.has_code(RECOVERY_REQUIRED) => {
                // It worked, but nobody heard the answer
                if self.recover(text(&challenge, "challengeId")?, false).await? {
                    return Ok(());
                }
                self.state.remove("challenge");
                self.save().await?;
                return Err(failure);
            }
            registration => registration?,
        };
        self.require_registration(&registration)?;
        let members = registration.as_object_mut().expect("answers are objects");
        self.operator_action = members.remove("operatorAction").and_then(|action| OperatorAction::read(&action));
        let admission_key = members.remove("admissionKey");
        self.adopt(registration)?;
        self.state.insert("ticketKeys".to_owned(), json!([]));
        self.delivered_key = admission_key;
        self.save().await
    }

    /// Makes sure that a challenge is meant for this provider and says what it signs.
    fn require_bound(&self, challenge: &Value, failure: &str) -> Result<(), Failure> {
        require(challenge, CHALLENGE)?;
        let context = &challenge["context"];
        if challenge["audience"] != self.config.origin || challenge["contextDigest"] != context_digest(context) {
            return Err(failure.into());
        }
        Ok(())
    }

    fn require_registration(&self, registration: &Value) -> Result<(), Failure> {
        require(registration, REGISTRATION)?;
        for field in ["registrationId", "instanceId", "keyId"] {
            text(registration, field)?;
        }
        let endpoint = ["serviceId", "publicAddress"].map(|field| registration.get(field));
        if endpoint[0].is_some() != endpoint[1].is_some() {
            return Err("Incomplete public endpoint metadata".into());
        }
        let is_text = |value: &Value| value.as_str().is_some_and(|text| !text.trim().is_empty());
        if !endpoint.into_iter().flatten().all(is_text) {
            return Err("Invalid public endpoint metadata".into());
        }
        if registration["provider"] != self.config.origin {
            return Err("Registration provider changed".into());
        }
        Ok(())
    }

    /// Takes tokens sealed with any key that is still in use, and asks for one if there is none.
    pub(super) async fn install_keys(&mut self) -> Result<(), Failure> {
        let now = unix_millis();
        let mut retained = self.state.get("ticketKeys").and_then(Value::as_array).cloned().unwrap_or_default();
        retained.retain(|key| key.get("retireAfter").is_none() || whole(key, "retireAfter").is_ok_and(|end| end > now));
        if let Some(delivered) = &self.delivered_key {
            retained.push(json!({"keyId": delivered["keyId"], "secret": delivered["secret"]}));
        }
        if retained.len() > MAX_KEYS {
            return Err("Too many admission key epochs".into());
        }
        // Reading a key is what refuses a broken one, so that comes before anything is written
        let read = |key: &Value| -> Result<AdmissionKey, String> {
            let retire_after = if key.get("retireAfter").is_some() { whole(key, "retireAfter")? } else { u64::MAX };
            Ok(AdmissionKey {
                id: text(key, "keyId")?.to_owned(),
                secret: text(key, "secret")?.to_owned(),
                retire_after,
            })
        };
        let keys = retained.iter().map(read).collect::<Result<Vec<_>, _>>()?;
        if keys.is_empty() {
            self.state.entry("keyRequestId").or_insert_with(|| new_intent().into());
        }
        if keys != self.installed_keys || keys.is_empty() {
            self.withdraw_checks();
        }
        self.host.keys.install(keys.clone())?;
        self.state.insert("ticketKeys".to_owned(), retained.into());
        self.delivered_key = None;
        self.save().await?;
        self.installed_keys = keys;
        Ok(())
    }

    /// Asks the provider for a new key to seal tokens with. The old one retires when it says so.
    pub(super) async fn rotate_admission_key(&mut self) -> Result<(), Failure> {
        self.require_resolved()?;
        self.install_keys().await?;
        if self.installed_keys.len() >= MAX_KEYS {
            return Err("Wait for retiring admission epochs before rotating again".into());
        }
        self.state.insert("keyRequestId".to_owned(), new_intent().into());
        self.save().await?;
        self.heartbeat().await
    }

    /// Replaces the key this host signs with.
    pub(super) async fn rotate_machine_key(&mut self) -> Result<(), Failure> {
        self.require_resolved()?;
        let replacement = MachineKey::generate();
        let jwk = replacement.public_jwk();
        self.state.insert("pendingPrivateKey".to_owned(), replacement.to_text().into());
        self.state.insert("pendingPublicKeyJwk".to_owned(), jwk.clone());
        self.save().await?;
        let intent = new_intent();
        let old_key = self.registration("keyId").to_owned();
        let payload = rotation(
            &self.config.origin,
            self.registration("instanceId"),
            &old_key,
            &replacement,
            self.saved_number("generation"),
            &intent,
        );
        let body = json!({"publicKeyJwk": jwk, "proof": replacement.sign(&payload)});
        let result = self.exchange(Call::post("rotate", &body).signed_as(intent)).await?;
        let new_key = text(&result, "keyId")?.to_owned();
        self.use_replacement_key(replacement);
        self.state["registration"]["keyId"] = new_key.into();
        self.save().await?;
        self.exchange(Call::post("retire", &json!({"keyId": old_key})).signed()).await?;
        Ok(())
    }

    /// Ends the registration. Such a host can never come back, so nothing about it is kept but its
    /// certificate.
    pub(super) async fn deregister(&mut self) -> Result<(), Failure> {
        self.exchange(Call::post("deregister", &json!({})).signed()).await?;
        self.started = false;
        self.shared.set_published(None);
        self.state = Map::new();
        self.outcomes.forget();
        self.save().await
    }
}

fn completion(challenge: &Value, nonce: &str, intent: &str, key: &MachineKey) -> Value {
    json!({
        "protocol": PROTOCOL,
        "challengeId": challenge["challengeId"],
        "proofNonce": nonce,
        "idempotencyKey": intent,
        "signature": key.sign(&proof(challenge, nonce, intent))
    })
}
