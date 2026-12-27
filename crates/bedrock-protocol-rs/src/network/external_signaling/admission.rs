//! The token a provider hands a player instead of telling the host about them.
//!
//! The player's client sends it back as an ICE user name fragment. It is sealed with a key the
//! provider gave this host, for this start of the host and for that client alone.
//!
//! Ported from: org/cloudburstmc/netty/signaling/admission/StatelessAdmissionCodec.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/external-signaling/src/main/java/org/cloudburstmc/netty/signaling/admission/StatelessAdmissionCodec.java
//!
//! Ported from: org/cloudburstmc/netty/signaling/admission/StatelessAdmissionValidator.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/external-signaling/src/main/java/org/cloudburstmc/netty/signaling/admission/StatelessAdmissionValidator.java

use std::sync::{Arc, Mutex, PoisonError};

use aes_gcm::aead::{Aead, Payload};
use aes_gcm::{Aes256Gcm, KeyInit, Nonce};
use base64::engine::general_purpose::STANDARD_NO_PAD;
use base64::Engine;
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};

use crate::network::nethernet::{IdentityPublicKey, MAX_ADVERTISED_MESSAGE_SIZE};

/// What every token starts with. The id of its key follows.
pub(super) const TOKEN_PREFIX: &str = "NXS1";
/// The longest a token may still be valid for, however long its provider meant it to be.
const MAX_TTL_MILLIS: u64 = 120_000;
/// Keys a provider may have in use at once.
const MAX_KEYS: usize = 8;
/// A token for a check of the provider instead of a player carries this much more.
const DIAGNOSTIC_BYTES: usize = 59;

/// What tokens for this start of the host are sealed for.
pub(super) fn audience(incarnation: &str) -> String {
    format!("nxs-stateless-host-v1/{incarnation}")
}

fn hmac_sha256(key: &[u8], parts: &[&[u8]]) -> [u8; 32] {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("HMAC takes keys of any length");
    for part in parts {
        mac.update(part);
    }
    mac.finalize().into_bytes().into()
}

/// Whether a text is made of what ICE credentials may contain.
pub(super) fn is_ice_text(text: &str, lengths: std::ops::RangeInclusive<usize>) -> bool {
    lengths.contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"+/".contains(&byte))
}

pub(super) fn is_key_id(id: &str) -> bool {
    id.len() == 4 && id.bytes().all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit())
}

/// A key the provider seals tokens with.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct AdmissionKey {
    pub id: String,
    /// 32 random bytes as base64url. Everything is derived from the text, never from the bytes.
    pub secret: String,
    /// When tokens under it stop counting, in milliseconds since 1970.
    pub retire_after: u64,
}

impl AdmissionKey {
    fn is_valid(&self) -> bool {
        let secret = self.secret.as_bytes();
        is_key_id(&self.id)
            && secret.len() == 43
            && secret.iter().all(|byte| byte.is_ascii_alphanumeric() || b"_-".contains(byte))
            // The last character only carries four bits
            && b"AEIMQUYcgkosw048".contains(&secret[42])
            && self.retire_after > 0
    }

    fn sealing_key(&self, audience: &str) -> [u8; 32] {
        hmac_sha256(self.secret.as_bytes(), &[b"nxs-stateless-aead-v1\0", audience.as_bytes()])
    }

    fn ice_password(&self, audience: &str, token: &str) -> String {
        let parts: [&[u8]; 4] = [b"nxs-stateless-ice-v1\0", audience.as_bytes(), b"\0", token.as_bytes()];
        STANDARD_NO_PAD.encode(&hmac_sha256(self.secret.as_bytes(), &parts)[..24])
    }

    fn identity_binding(&self, audience: &str, key: &IdentityPublicKey) -> [u8; 16] {
        let encoded = key.to_base64();
        let parts: [&[u8]; 4] = [b"nxs-identity-binding-v1\0", audience.as_bytes(), b"\0", encoded.as_bytes()];
        let mut binding = [0; 16];
        binding.copy_from_slice(&hmac_sha256(self.secret.as_bytes(), &parts)[..16]);
        binding
    }
}

impl std::fmt::Debug for AdmissionKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "AdmissionKey({})", self.id)
    }
}

/// What a token says about the player's connection.
#[derive(Clone)]
pub(super) struct Claims {
    /// In milliseconds since 1970, though a token only counts whole seconds.
    pub expires_at: u64,
    /// The SHA-256 digest of the client's DTLS certificate.
    pub fingerprint: [u8; 32],
    pub sctp_port: u16,
    pub max_message_size: u32,
    /// Stands for the key of the player's login, which the provider knows and this host will see.
    pub identity_binding: [u8; 16],
    /// The client's own number. Zero marks a check of the provider.
    pub network_id: u64,
    pub ice_password: String,
    /// What a check of the provider proves itself with. Empty for players.
    pub diagnostic: Vec<u8>,
}

impl Claims {
    fn read(plain: &[u8]) -> Option<Self> {
        if plain.len() < 89 {
            return None;
        }
        let end = 67 + usize::from(plain[66]);
        let claims = Self {
            expires_at: u64::from(u32::from_be_bytes(plain[..4].try_into().ok()?)) * 1000,
            fingerprint: plain[4..36].try_into().ok()?,
            sctp_port: u16::from_be_bytes(plain[36..38].try_into().ok()?),
            max_message_size: u32::from_be_bytes(plain[38..42].try_into().ok()?),
            identity_binding: plain[42..58].try_into().ok()?,
            network_id: u64::from_be_bytes(plain[58..66].try_into().ok()?),
            ice_password: std::str::from_utf8(plain.get(67..end)?).ok()?.to_owned(),
            diagnostic: plain[end..].to_vec(),
        };
        let extra = if claims.is_diagnostic() { DIAGNOSTIC_BYTES } else { 0 };
        let valid = claims.expires_at > 0
            && claims.sctp_port > 0
            && (1..=MAX_ADVERTISED_MESSAGE_SIZE as u32).contains(&claims.max_message_size)
            && is_ice_text(&claims.ice_password, 22..=91)
            && claims.diagnostic.len() == extra;
        valid.then_some(claims)
    }

    pub fn is_diagnostic(&self) -> bool {
        self.network_id == 0
    }
}

/// A token this host's provider really issued, for the client that sent it.
pub(super) struct Admission {
    /// Names the token without giving it away.
    pub id: String,
    pub local_ufrag: String,
    pub local_password: String,
    pub remote_ufrag: String,
    pub claims: Claims,
    key: Arc<AdmissionKey>,
    audience: Arc<str>,
}

impl Admission {
    /// The key the token was sealed with.
    pub fn key_id(&self) -> &str {
        &self.key.id
    }

    /// Whether a login is signed by the player the token was issued to.
    pub fn is_for(&self, login_key: &IdentityPublicKey) -> bool {
        self.key.identity_binding(&self.audience, login_key) == self.claims.identity_binding
    }
}

pub(super) fn token_id(token: &str) -> String {
    hex(&Sha256::digest(token)[..16])
}

pub(super) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The keys tokens may be sealed with right now.
pub(super) struct AdmissionKeys {
    audience: Arc<str>,
    /// From the oldest to the newest.
    installed: Mutex<Vec<Arc<AdmissionKey>>>,
}

impl AdmissionKeys {
    pub fn new(audience: String) -> Self {
        Self { audience: audience.into(), installed: Mutex::default() }
    }

    fn installed(&self) -> std::sync::MutexGuard<'_, Vec<Arc<AdmissionKey>>> {
        self.installed.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Takes the place of all keys before, or changes nothing if one of them is not right.
    ///
    /// A player who was let in under a key that is gone now can still finish their login.
    pub fn install(&self, keys: Vec<AdmissionKey>) -> Result<(), String> {
        if keys.len() > MAX_KEYS {
            return Err("At most eight admission epochs".to_owned());
        }
        let repeated = |at: usize| keys[..at].iter().any(|earlier| earlier.id == keys[at].id);
        if (0..keys.len()).any(|at| !keys[at].is_valid() || repeated(at)) {
            return Err("Invalid admission key snapshot".to_owned());
        }
        *self.installed() = keys.into_iter().map(Arc::new).collect();
        Ok(())
    }

    /// Forgets keys that are over.
    pub fn retire(&self, now: u64) {
        self.installed().retain(|key| key.retire_after > now);
    }

    /// The newest key in use, which is the one to announce.
    pub fn newest(&self, now: u64) -> Option<String> {
        let installed = self.installed();
        installed.iter().rev().find(|key| key.retire_after > now).map(|key| key.id.clone())
    }

    /// Whether a key is in use, and stays so until a time.
    pub fn holds(&self, id: &str, now: u64, until: u64) -> bool {
        self.installed().iter().any(|key| key.id == id && key.retire_after > now && key.retire_after >= until)
    }

    /// Whether the key of a token is still in use.
    pub fn uses(&self, admission: &Admission, now: u64) -> bool {
        self.installed().iter().any(|key| *key == admission.key && key.retire_after > now)
    }

    /// Opens the token a client named as this side of the connection. `None` for everything that is
    /// not a token for this host and that client, now.
    pub fn open(&self, token: &str, remote_ufrag: &str, now: u64) -> Option<Admission> {
        if !is_ice_text(token, 9..=256) || !is_ice_text(remote_ufrag, 4..=256) || !token.starts_with(TOKEN_PREFIX) {
            return None;
        }
        let (header, sealed) = token.split_at(8);
        let key = {
            let installed = self.installed();
            installed.iter().find(|key| key.id == header[4..] && key.retire_after > now)?.clone()
        };
        // Refuses a second spelling of the same bytes as well
        let envelope = STANDARD_NO_PAD.decode(sealed).ok()?;
        if !(117..=186).contains(&envelope.len()) {
            return None;
        }
        let (nonce, sealed) = envelope.split_at(12);
        let bound_to = bound_to(header, &self.audience, remote_ufrag);
        let cipher = Aes256Gcm::new(&key.sealing_key(&self.audience).into());
        let sealed = Payload { msg: sealed, aad: bound_to.as_bytes() };
        let claims = Claims::read(&cipher.decrypt(&Nonce::try_from(nonce).ok()?, sealed).ok()?)?;
        if claims.expires_at <= now || claims.expires_at - now > MAX_TTL_MILLIS {
            return None;
        }
        Some(Admission {
            id: token_id(token),
            local_ufrag: token.to_owned(),
            local_password: key.ice_password(&self.audience, token),
            remote_ufrag: remote_ufrag.to_owned(),
            claims,
            key,
            audience: self.audience.clone(),
        })
    }
}

/// What a token is only good together with.
fn bound_to(header: &str, audience: &str, remote_ufrag: &str) -> String {
    format!("nxs-stateless-admission-v1\0{header}\0{audience}\0{remote_ufrag}")
}

/// What a provider does with the same key.
#[cfg(any(test, feature = "test-utils"))]
#[expect(clippy::unwrap_used, reason = "only for tests")]
pub(super) mod issuing {
    use super::*;

    pub struct Credentials {
        pub ufrag: String,
        pub password: String,
    }

    impl Claims {
        pub fn write(&self) -> Vec<u8> {
            let mut plain = ((self.expires_at / 1000) as u32).to_be_bytes().to_vec();
            plain.extend(self.fingerprint);
            plain.extend(self.sctp_port.to_be_bytes());
            plain.extend(self.max_message_size.to_be_bytes());
            plain.extend(self.identity_binding);
            plain.extend(self.network_id.to_be_bytes());
            plain.push(self.ice_password.len() as u8);
            plain.extend(self.ice_password.as_bytes());
            plain.extend(&self.diagnostic);
            plain
        }
    }

    impl AdmissionKey {
        pub fn seal(&self, audience: &str, remote_ufrag: &str, plain: &[u8], nonce: [u8; 12]) -> Credentials {
            let header = format!("{TOKEN_PREFIX}{}", self.id);
            let bound_to = bound_to(&header, audience, remote_ufrag);
            let cipher = Aes256Gcm::new(&self.sealing_key(audience).into());
            let sealed = Payload { msg: plain, aad: bound_to.as_bytes() };
            let sealed = cipher.encrypt(&nonce.into(), sealed).unwrap();
            let ufrag = header + &STANDARD_NO_PAD.encode([&nonce[..], &sealed].concat());
            Credentials { password: self.ice_password(audience, &ufrag), ufrag }
        }

        pub fn binding(&self, audience: &str, key: &IdentityPublicKey) -> [u8; 16] {
            self.identity_binding(audience, key)
        }
    }
}

/// Ported from: org/cloudburstmc/netty/signaling/admission/StatelessAdmissionValidatorTest.java
/// Ported from: org/cloudburstmc/netty/signaling/admission/StatelessAdmissionRejectionTest.java
#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::super::testing::fixture;
    use super::*;

    struct Vectors {
        json: Value,
        key: AdmissionKey,
        audience: String,
        token: String,
        remote: String,
        now: u64,
    }

    fn vectors() -> Vectors {
        let json = fixture("stateless-admission-v1");
        let text = |value: &Value| value.as_str().unwrap().to_owned();
        Vectors {
            key: AdmissionKey {
                id: text(&json["context"]["keyId"]),
                secret: text(&json["context"]["secret"]),
                retire_after: u64::MAX,
            },
            audience: text(&json["context"]["audience"]),
            token: text(&json["expected"]["localUfrag"]),
            remote: text(&json["clientIceUfrag"]),
            now: json["now"].as_u64().unwrap(),
            json,
        }
    }

    impl Vectors {
        fn keys(&self) -> AdmissionKeys {
            let keys = AdmissionKeys::new(self.audience.clone());
            keys.install(vec![self.key.clone()]).unwrap();
            keys
        }

        fn claims(&self) -> Claims {
            Claims {
                expires_at: (self.now + 30_000) / 1000 * 1000,
                fingerprint: [0; 32],
                sctp_port: 5000,
                max_message_size: 262_144,
                identity_binding: [0; 16],
                network_id: 42,
                ice_password: "aPasswordOfTwentyFiveChars".to_owned(),
                diagnostic: Vec::new(),
            }
        }

        fn opens(&self, plain: &[u8]) -> bool {
            let token = self.key.seal(&self.audience, &self.remote, plain, [0; 12]).ufrag;
            self.keys().open(&token, &self.remote, self.now).is_some()
        }
    }

    #[test]
    fn opens_and_writes_the_same_token_as_the_reference() {
        let vectors = vectors();
        let admission = vectors.keys().open(&vectors.token, &vectors.remote, vectors.now).unwrap();
        let expected = &vectors.json["claims"];
        let claims = &admission.claims;
        assert_eq!(expected["expiresAt"], claims.expires_at);
        assert_eq!(expected["clientFingerprintHex"], hex(&claims.fingerprint));
        assert_eq!(expected["clientIcePwd"], claims.ice_password);
        assert_eq!(expected["clientSctpPort"], claims.sctp_port);
        assert_eq!(expected["clientMaxMessageSize"], claims.max_message_size);
        assert_eq!(expected["networkId"], claims.network_id.to_string());
        assert_eq!(expected["identityBindingHex"], hex(&claims.identity_binding));
        assert_eq!(vectors.json["expected"]["icePwd"], admission.local_password);
        assert!(!claims.is_diagnostic());

        let nonce = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];
        let issued = vectors.key.seal(&vectors.audience, &vectors.remote, &claims.write(), nonce);
        assert_eq!((issued.ufrag, issued.password), (vectors.token.clone(), admission.local_password.clone()));

        let player =
            IdentityPublicKey::from_base64(vectors.json["identity"]["canonicalCpk"].as_str().unwrap()).unwrap();
        assert!(admission.is_for(&player));
        let other = crate::network::nethernet::OperatorIdentity::generate("other").public_key();
        assert!(!admission.is_for(&other));
    }

    #[test]
    fn only_counts_for_its_client_host_key_and_time() {
        let vectors = vectors();
        let keys = vectors.keys();
        let expiry = vectors.json["claims"]["expiresAt"].as_u64().unwrap();
        assert!(keys.open(&vectors.token, &vectors.remote, expiry - 1).is_some());
        assert!(keys.open(&vectors.token, &vectors.remote, expiry).is_none());
        assert!(keys.open(&vectors.token, &vectors.remote, expiry - MAX_TTL_MILLIS).is_some());
        assert!(keys.open(&vectors.token, &vectors.remote, expiry - MAX_TTL_MILLIS - 1).is_none());
        assert!(keys.open(&vectors.token, "someoneElseUfrag", vectors.now).is_none());

        let elsewhere = AdmissionKeys::new(audience("ffffffffffffffffffffffffffffffff"));
        elsewhere.install(vec![vectors.key.clone()]).unwrap();
        assert!(elsewhere.open(&vectors.token, &vectors.remote, vectors.now).is_none());

        let secret = "JqwJXXCJs74ZVL_KmUrdKSAHk6Ja_gRFYUOmuQsvQqI".to_owned();
        keys.install(vec![AdmissionKey { secret, ..vectors.key.clone() }]).unwrap();
        assert!(keys.open(&vectors.token, &vectors.remote, vectors.now).is_none());
    }

    #[test]
    fn refuses_what_is_not_quite_a_token() {
        let vectors = vectors();
        let keys = vectors.keys();
        let resealed = |envelope: &[u8]| format!("NXS1K001{}", STANDARD_NO_PAD.encode(envelope));
        let envelope = STANDARD_NO_PAD.decode(&vectors.token[8..]).unwrap();
        let mut edited = envelope.clone();
        *edited.iter_mut().rev().nth(19).unwrap() ^= 1;
        // The last character has spare bits, and setting them decodes to the same bytes
        let canonical = resealed(&[0; 118]);
        for refused in [
            String::new(),
            "NXS1K".to_owned(),
            "NXS1K001".to_owned(),
            format!("NXS2{}", &vectors.token[4..]),
            format!("NXS1K999{}", &vectors.token[8..]),
            format!("{}=", vectors.token),
            format!("{}B", &canonical[..canonical.len() - 1]),
            resealed(&[0; 116]),
            resealed(&[0; 187]),
            resealed(&edited),
        ] {
            assert!(keys.open(&refused, &vectors.remote, vectors.now).is_none(), "{refused}");
        }
        assert_eq!(resealed(&envelope), vectors.token);
        assert!(keys.open(&vectors.token, "sh", vectors.now).is_none());
    }

    #[test]
    fn refuses_claims_no_connection_could_have() {
        let vectors = vectors();
        assert!(vectors.opens(&vectors.claims().write()));
        type Change = fn(&mut Claims);
        let changes: [Change; 6] = [
            |claims| claims.sctp_port = 0,
            |claims| claims.max_message_size = 0,
            |claims| claims.max_message_size = 262_145,
            |claims| claims.ice_password = "not a valid ice password!!".to_owned(),
            |claims| claims.ice_password = "tooShort".to_owned(),
            |claims| claims.network_id = 0,
        ];
        for (index, change) in changes.iter().enumerate() {
            let mut claims = vectors.claims();
            change(&mut claims);
            assert!(!vectors.opens(&claims.write()), "change {index}");
        }
        for length in [25, 27] {
            let mut plain = vectors.claims().write();
            plain[66] = length;
            assert!(!vectors.opens(&plain), "a password length of {length}");
        }

        let check = Claims { network_id: 0, diagnostic: vec![1; DIAGNOSTIC_BYTES], ..vectors.claims() };
        assert!(vectors.opens(&check.write()));
        assert!(!vectors.opens(&Claims { network_id: 1, ..check }.write()));
    }

    #[test]
    fn keys_are_replaced_together_or_not_at_all() {
        let vectors = vectors();
        let keys = vectors.keys();
        let key = |id: &str, retire_after| AdmissionKey { id: id.to_owned(), retire_after, ..vectors.key.clone() };
        let now = vectors.now;
        for refused in [
            vec![key("k001", u64::MAX)],
            vec![key("K1", u64::MAX)],
            vec![AdmissionKey { secret: "too-short".to_owned(), ..vectors.key.clone() }],
            vec![key("K002", u64::MAX), key("K002", u64::MAX)],
            vec![key("K002", 0)],
            (0..9).map(|id| key(&format!("K00{id}"), u64::MAX)).collect(),
        ] {
            assert!(keys.install(refused).is_err());
            assert_eq!(keys.newest(now).as_deref(), Some("K001"));
        }
        assert!(!format!("{:?}", vectors.key).contains(&vectors.key.secret));

        keys.install(vec![key("K001", now + 20_000), key("K002", now + 40_000)]).unwrap();
        assert_eq!(keys.newest(now).as_deref(), Some("K002"));
        assert!(keys.holds("K001", now, now + 20_000) && !keys.holds("K001", now, now + 20_001));
        assert!(keys.open(&vectors.token, &vectors.remote, now).is_some());
        assert!(keys.open(&vectors.token, &vectors.remote, now + 20_000).is_none());
        keys.retire(now + 20_000);
        assert!(!keys.holds("K001", now, now));
        keys.retire(now + 40_000);
        assert_eq!(keys.newest(now), None);
    }
}
