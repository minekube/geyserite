//! Who is on either end: the operator key answers are signed with, and the player's token.
//!
//! A description carries an assertion: a token that names a P-384 key, and that key's signature
//! over the description's DTLS fingerprints, which ties the token to the connection.
//!
//! Ported from: org/cloudburstmc/netty/util/nethernet/OperatorIdentity.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/transport-nethernet/src/main/java/org/cloudburstmc/netty/util/nethernet/OperatorIdentity.java
//!
//! Ported from: org/cloudburstmc/netty/util/nethernet/IdentityUtils.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/transport-nethernet/src/main/java/org/cloudburstmc/netty/util/nethernet/IdentityUtils.java
//!
//! Ported from: org/cloudburstmc/netty/util/nethernet/TransportIdentityBinding.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/transport-nethernet/src/main/java/org/cloudburstmc/netty/util/nethernet/TransportIdentityBinding.java

use std::future::Future;
use std::io;
use std::path::Path;
use std::pin::Pin;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use base64::Engine;
use p384::ecdsa::signature::{Signer, Verifier};
use p384::ecdsa::{Signature, SigningKey, VerifyingKey};
use p384::pkcs8::{DecodePrivateKey, DecodePublicKey};
use rand::rngs::OsRng;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// The SPKI encoding of a P-384 key up to its uncompressed point.
const SPKI_PREFIX: [u8; 23] = [
    0x30, 0x76, 0x30, 0x10, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06, 0x05, 0x2b,
    0x81, 0x04, 0x00, 0x22, 0x03, 0x62, 0x00,
];

/// The claims of a token.
pub type Claims = Map<String, Value>;

/// A P-384 public key, in the one encoding that makes two spellings of a key compare equal.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct IdentityPublicKey([u8; 120]);

impl IdentityPublicKey {
    /// Reads a key as a token's `cpk` claim and a login chain's `identityPublicKey` carry it.
    pub fn from_base64(encoded: &str) -> Option<Self> {
        let der = STANDARD.decode(encoded).ok()?;
        p384::PublicKey::from_public_key_der(&der).ok().map(|key| Self::of(&key.into()))
    }

    pub fn to_base64(&self) -> String {
        STANDARD.encode(self.0)
    }

    fn of(key: &VerifyingKey) -> Self {
        let mut spki = [0; 120];
        spki[..23].copy_from_slice(&SPKI_PREFIX);
        spki[23..].copy_from_slice(key.to_encoded_point(false).as_bytes());
        Self(spki)
    }

    fn verifying_key(&self) -> VerifyingKey {
        VerifyingKey::from_sec1_bytes(&self.0[23..]).expect("only valid points are stored")
    }
}

impl std::fmt::Debug for IdentityPublicKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.to_base64())
    }
}

/// The key a server signs its answers with, and the name it carries.
///
/// Clients pin the key, so it has to stay the same across restarts.
pub struct OperatorIdentity {
    key: SigningKey,
    domain: String,
    token: String,
}

impl OperatorIdentity {
    /// A new identity that is not stored.
    pub fn generate(domain: &str) -> Self {
        Self::of(SigningKey::random(&mut OsRng), domain)
    }

    fn of(key: SigningKey, domain: &str) -> Self {
        #[derive(Serialize)]
        struct Token<'a> {
            cpk: String,
            iat: u64,
            iss: &'a str,
        }
        let claims = Token {
            cpk: IdentityPublicKey::of(key.verifying_key()).to_base64(),
            iat: unix_seconds(),
            iss: domain,
        };
        let payload = serde_json::to_vec(&claims).expect("strings and numbers serialize");
        let (header, signature) = sign(&key, &payload);
        let token = format!("{header}.{}.{signature}", URL_SAFE_NO_PAD.encode(payload));
        Self {
            key,
            domain: domain.to_owned(),
            token,
        }
    }

    /// What a player signs an offer with. The claims are the ones of the player's token.
    #[cfg(any(test, feature = "test-utils"))]
    pub(super) fn of_player(key: SigningKey, claims: &Claims) -> Self {
        let payload = serde_json::to_vec(claims).expect("a JSON object serializes");
        let (header, signature) = sign(&key, &payload);
        let token = format!("{header}.{}.{signature}", URL_SAFE_NO_PAD.encode(payload));
        Self { key, domain: "client".to_owned(), token }
    }

    /// Loads the identity from a PEM private key, creating a new one there on first use.
    ///
    /// The file is readable only by its owner and never replaced once it exists, because clients
    /// pin the key and a new one prompts every returning player again. Java reads the same file.
    pub fn load_or_create(path: &Path, domain: &str) -> io::Result<Self> {
        match std::fs::symlink_metadata(path) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                return Err(invalid("the identity key must not be a symbolic link"));
            }
            Ok(metadata) => restrict_to_owner(path, &metadata)?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => create_key(path)?,
            Err(error) => return Err(error),
        }
        Ok(Self::of(read_key(&std::fs::read_to_string(path)?)?, domain))
    }

    pub fn public_key(&self) -> IdentityPublicKey {
        IdentityPublicKey::of(self.key.verifying_key())
    }

    /// Inserts this identity's assertion ahead of the first media line. The description has to be
    /// finished, because the signature covers exactly its fingerprints.
    pub(super) fn with_assertion(&self, sdp: &str) -> Result<String, String> {
        let (header, signature) = sign(&self.key, canonical_fingerprints(sdp)?.as_bytes());
        let assertion = Assertion {
            token: self.token.clone(),
            fingerprints: format!("{header}..{signature}"),
        };
        let identity = RawIdentity {
            idp: Some(Idp {
                domain: self.domain.clone(),
                protocol: "default".to_owned(),
            }),
            assertion: serde_json::to_string(&assertion).map_err(|error| error.to_string())?,
        };
        let json = serde_json::to_string(&identity).map_err(|error| error.to_string())?;
        let line = format!("a=identity:{}\r\n", STANDARD.encode(json));
        let at = if sdp.starts_with("m=") {
            0
        } else {
            sdp.find("\nm=").map_or(sdp.len(), |newline| newline + 1)
        };
        let mut signed = sdp.to_owned();
        signed.insert_str(at, &line);
        Ok(signed)
    }
}

/// The header and the signature of a compact ES384 JWS.
fn sign(key: &SigningKey, payload: &[u8]) -> (String, String) {
    let header = URL_SAFE_NO_PAD.encode(r#"{"alg":"ES384"}"#);
    let signature: Signature =
        key.sign(format!("{header}.{}", URL_SAFE_NO_PAD.encode(payload)).as_bytes());
    (header, URL_SAFE_NO_PAD.encode(signature.to_bytes()))
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn read_key(pem: &str) -> io::Result<SigningKey> {
    let key = if pem.contains("BEGIN EC PRIVATE KEY") {
        p384::SecretKey::from_sec1_pem(pem).ok()
    } else {
        p384::SecretKey::from_pkcs8_pem(pem).ok()
    };
    key.map(SigningKey::from)
        .ok_or_else(|| invalid("expected an unencrypted P-384 private key in PEM form"))
}

/// SEC1 with the curve and the public point, which Java cannot recover on its own.
fn write_key(key: &SigningKey) -> String {
    let mut der = vec![0x30, 0x81, 0xA4, 0x02, 0x01, 0x01, 0x04, 0x30];
    der.extend_from_slice(&key.to_bytes());
    der.extend_from_slice(&[0xA0, 0x07, 0x06, 0x05, 0x2B, 0x81, 0x04, 0x00, 0x22]);
    der.extend_from_slice(&[0xA1, 0x64, 0x03, 0x62, 0x00]);
    der.extend_from_slice(key.verifying_key().to_encoded_point(false).as_bytes());

    let mut pem = "-----BEGIN EC PRIVATE KEY-----\n".to_owned();
    for line in STANDARD.encode(der).as_bytes().chunks(64) {
        pem.push_str(std::str::from_utf8(line).expect("base64 is ASCII"));
        pem.push('\n');
    }
    pem.push_str("-----END EC PRIVATE KEY-----\n");
    pem
}

fn create_key(path: &Path) -> io::Result<()> {
    use std::io::Write;

    let directory = path.parent().filter(|parent| !parent.as_os_str().is_empty()).unwrap_or(Path::new("."));
    std::fs::create_dir_all(directory)?;
    let temporary = directory.join(format!(".identity-{:016x}.pem", rand::random::<u64>()));
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);

    let mut file = options.open(&temporary)?;
    let published = file
        .write_all(write_key(&SigningKey::random(&mut OsRng)).as_bytes())
        .and_then(|()| file.sync_all())
        // A link never replaces a key another process created in the meantime
        .and_then(|()| match std::fs::hard_link(&temporary, path) {
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => Ok(()),
            Err(_) => std::fs::rename(&temporary, path),
            Ok(()) => Ok(()),
        });
    let _ = std::fs::remove_file(&temporary);
    published
}

/// Tightens only a file that is too open, as the key may sit on a read-only mount.
#[cfg(unix)]
fn restrict_to_owner(path: &Path, metadata: &std::fs::Metadata) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    if metadata.permissions().mode() & 0o177 != 0 {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}

/// No Java counterpart. Other systems have no such permissions, a file belongs to its user there.
#[cfg(not(unix))]
fn restrict_to_owner(_path: &Path, _metadata: &std::fs::Metadata) -> io::Result<()> {
    Ok(())
}

#[derive(Serialize, Deserialize)]
struct Idp {
    domain: String,
    protocol: String,
}

/// The assertion is JSON inside a JSON string.
#[derive(Serialize, Deserialize)]
struct RawIdentity {
    idp: Option<Idp>,
    assertion: String,
}

#[derive(Serialize, Deserialize)]
struct Assertion {
    token: String,
    fingerprints: String,
}

/// Decides whether the token in an offer is trusted.
///
/// This is only the first half. Whichever is chosen, the assertion's signature over the
/// fingerprints is still verified against the key the token names.
pub trait TokenTrust: Send + Sync {
    /// Fetches what checking a token takes ahead of the first one.
    fn prepare(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(std::future::ready(()))
    }

    /// The token's claims, or why it is not trusted.
    fn claims<'a>(
        &'a self,
        token: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<Claims, String>> + Send + 'a>>;
}

/// Reads the claims without checking who signed the token, for peers that cannot present one from
/// Minecraft. It must still carry an expiry and be within it.
pub struct AnyToken;

impl TokenTrust for AnyToken {
    fn claims<'a>(
        &'a self,
        token: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<Claims, String>> + Send + 'a>> {
        Box::pin(std::future::ready(unverified_claims(token)))
    }
}

fn unverified_claims(token: &str) -> Result<Claims, String> {
    let mut parts = token.split('.');
    let (Some(_), Some(payload), Some(_), None) = (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err("it is not a compact JWT".to_owned());
    };
    let claims: Claims = URL_SAFE_NO_PAD
        .decode(payload)
        .ok()
        .and_then(|payload| serde_json::from_slice(&payload).ok())
        .ok_or("its payload is not a JSON object")?;
    let now = unix_seconds() as f64;
    let time = |name: &str| claims.get(name).map(|value| value.as_f64().ok_or("a time is not a number"));
    let expiry = time("exp").ok_or("it carries no expiry")??;
    if expiry <= now {
        return Err("it has expired".to_owned());
    }
    if time("nbf").transpose()?.is_some_and(|not_before| not_before > now) {
        return Err("it is not valid yet".to_owned());
    }
    Ok(claims)
}

fn unix_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

/// The player an offer's validated assertion names.
#[derive(Debug, Clone)]
pub struct PlayerIdentity {
    /// The key the login chain has to be signed with.
    pub public_key: IdentityPublicKey,
    /// The player's name, as far as the token can be trusted.
    pub name: Option<String>,
}

/// Validates an offer against its own identity assertion.
pub(super) async fn validate_offer(sdp: &str, trust: &dyn TokenTrust) -> Result<PlayerIdentity, String> {
    let encoded = sdp
        .lines()
        .find_map(|line| line.strip_prefix("a=identity:"))
        .ok_or("the offer carries no identity assertion")?;
    let assertion: Assertion = STANDARD
        .decode(encoded.trim())
        .ok()
        .and_then(|json| serde_json::from_slice::<RawIdentity>(&json).ok())
        .and_then(|raw| serde_json::from_str(&raw.assertion).ok())
        .ok_or("the identity assertion could not be read")?;

    let claims = trust
        .claims(&assertion.token)
        .await
        .map_err(|reason| format!("the identity token is not trusted here: {reason}"))?;
    let public_key = claims
        .get("cpk")
        .and_then(Value::as_str)
        .and_then(IdentityPublicKey::from_base64)
        .ok_or("the identity token names no usable key")?;

    if !signs(&public_key, &assertion.fingerprints, &canonical_fingerprints(sdp)?) {
        return Err("the identity assertion does not match the offer".to_owned());
    }
    Ok(PlayerIdentity {
        public_key,
        name: claims.get("xname").and_then(Value::as_str).map(str::to_owned),
    })
}

/// Whether a detached ES384 JWS signs the payload.
fn signs(key: &IdentityPublicKey, detached: &str, payload: &str) -> bool {
    let Some((header, signature)) = detached.split_once("..") else {
        return false;
    };
    let algorithm = URL_SAFE_NO_PAD
        .decode(header)
        .ok()
        .and_then(|json| serde_json::from_slice::<Claims>(&json).ok())
        .and_then(|header| header.get("alg")?.as_str().map(str::to_owned));
    let signature = URL_SAFE_NO_PAD
        .decode(signature)
        .ok()
        .and_then(|bytes| Signature::from_slice(&bytes).ok());
    let signed = format!("{header}.{}", URL_SAFE_NO_PAD.encode(payload));
    algorithm.as_deref() == Some("ES384")
        && signature.is_some_and(|signature| key.verifying_key().verify(signed.as_bytes(), &signature).is_ok())
}

/// What an assertion signs: every fingerprint of the description, in order.
fn canonical_fingerprints(sdp: &str) -> Result<String, String> {
    let fingerprints = sdp
        .lines()
        .filter_map(|line| line.strip_prefix("a=fingerprint:"))
        .map(|line| match line.trim().split(' ').collect::<Vec<_>>()[..] {
            [algorithm, digest] => Ok(format!(r#"{{"algorithm":"{algorithm}","digest":"{digest}"}}"#)),
            _ => Err("the offer carries a malformed fingerprint".to_owned()),
        })
        .collect::<Result<Vec<_>, _>>()?;
    if fingerprints.is_empty() {
        return Err("the offer carries no fingerprint".to_owned());
    }
    Ok(format!(r#"{{"fingerprint":[{}]}}"#, fingerprints.join(",")))
}

/// Ties the login chain to the identity that opened the transport, for one login.
///
/// On RakNet the encryption handshake does this: only the holder of the chain's key can read what
/// follows. NetherNet skips that handshake, so without this check a stolen chain could be replayed.
pub(crate) struct TransportIdentityBinding(Mutex<Option<IsPlayer>>);

/// Whether a login key is the one of the player who opened the transport.
type IsPlayer = Box<dyn Fn(&IdentityPublicKey) -> bool + Send>;

impl TransportIdentityBinding {
    pub fn new(is_player: impl Fn(&IdentityPublicKey) -> bool + Send + 'static) -> Self {
        Self(Mutex::new(Some(Box::new(is_player))))
    }

    /// For a player who showed the key itself.
    pub fn to_player(expected: IdentityPublicKey) -> Self {
        Self::new(move |key| *key == expected)
    }

    /// Whether nobody logged in yet.
    pub fn is_pending(&self) -> bool {
        self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).is_some()
    }

    fn spend(&self) -> Result<IsPlayer, &'static str> {
        let binding = self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).take();
        binding.ok_or("the transport identity binding has already been consumed")
    }

    /// Spends the binding on a player that a trusted proxy vouches for. Returns why the login must
    /// be refused.
    pub fn accept_forwarded_identity(&self) -> Result<(), &'static str> {
        self.spend().map(drop)
    }

    /// Spends the binding on one login, whatever the outcome. Returns why it must be refused.
    pub fn mismatch(&self, identity_public_key: &str) -> Result<(), &'static str> {
        let is_player = self.spend()?;
        let key = IdentityPublicKey::from_base64(identity_public_key)
            .ok_or("the transport or login identity key is invalid")?;
        if is_player(&key) {
            Ok(())
        } else {
            Err("the login key does not match the admitted transport identity")
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    const SDP: &str = "v=0\r\na=fingerprint:sha-256 AA:BB\r\nm=application 9 UDP/DTLS/SCTP webrtc-datachannel\r\n";

    /// An offer as a player's own client signs it.
    pub(in super::super) fn player_offer(sdp: &str, key: &SigningKey, claims: Value) -> String {
        let identity = OperatorIdentity::of_player(key.clone(), claims.as_object().unwrap());
        identity.with_assertion(sdp).unwrap()
    }

    pub(in super::super) fn claims_of(key: &SigningKey) -> Value {
        serde_json::json!({
            "cpk": IdentityPublicKey::of(key.verifying_key()).to_base64(),
            "xid": "2535400000000001",
            "xname": "Player",
            "exp": unix_seconds() + 60,
        })
    }

    fn without(mut claims: Value, name: &str) -> Value {
        claims.as_object_mut().unwrap().remove(name);
        claims
    }

    #[test]
    fn signs_the_fingerprints_the_way_java_reads_them() {
        assert_eq!(
            canonical_fingerprints(SDP).unwrap(),
            r#"{"fingerprint":[{"algorithm":"sha-256","digest":"AA:BB"}]}"#
        );
        let identity = OperatorIdentity::generate("Geyser-Test");
        let signed = identity.with_assertion(SDP).unwrap();
        let lines: Vec<&str> = signed.split("\r\n").collect();
        assert!(lines[2].starts_with("a=identity:") && lines[3].starts_with("m="));

        let json = STANDARD.decode(&lines[2]["a=identity:".len()..]).unwrap();
        let raw: Value = serde_json::from_slice(&json).unwrap();
        assert_eq!(raw["idp"], serde_json::json!({"domain": "Geyser-Test", "protocol": "default"}));
        let assertion: Value = serde_json::from_str(raw["assertion"].as_str().unwrap()).unwrap();
        let token: Vec<&str> = assertion["token"].as_str().unwrap().split('.').collect();
        let claims: Value = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(token[1]).unwrap()).unwrap();
        assert_eq!(claims["iss"], "Geyser-Test");
        assert_eq!(claims["cpk"], identity.public_key().to_base64());
        assert!(claims.get("exp").is_none());
    }

    #[tokio::test]
    async fn accepts_only_an_offer_its_own_key_signed() {
        let key = SigningKey::random(&mut OsRng);
        let offer = player_offer(SDP, &key, claims_of(&key));
        let player = validate_offer(&offer, &AnyToken).await.unwrap();
        assert_eq!(player.name.as_deref(), Some("Player"));
        assert_eq!(player.public_key, IdentityPublicKey::of(key.verifying_key()));

        let stranger = SigningKey::random(&mut OsRng);
        for (refused, reason) in [
            (SDP.to_owned(), "carries no identity"),
            (offer.replace("AA:BB", "AA:BC"), "does not match the offer"),
            (offer.replace("a=fingerprint", "a=finger"), "no fingerprint"),
            // A token somebody else was given, signed over by a key it does not name
            (player_offer(SDP, &stranger, claims_of(&key)), "does not match the offer"),
            (player_offer(SDP, &key, without(claims_of(&key), "exp")), "no expiry"),
            (player_offer(SDP, &key, without(claims_of(&key), "cpk")), "no usable key"),
            (
                {
                    let mut expired = claims_of(&key);
                    expired["exp"] = 1.into();
                    player_offer(SDP, &key, expired)
                },
                "has expired",
            ),
        ] {
            let error = validate_offer(&refused, &AnyToken).await.unwrap_err();
            assert!(error.contains(reason), "{error} should say {reason}");
        }
    }

    #[test]
    fn a_binding_decides_one_login() {
        let key = OperatorIdentity::generate("a").public_key();
        let other = OperatorIdentity::generate("b").public_key();

        let binding = TransportIdentityBinding::to_player(key);
        assert!(binding.is_pending());
        assert_eq!(binding.mismatch(&key.to_base64()), Ok(()));
        assert!(!binding.is_pending());
        assert!(binding.mismatch(&key.to_base64()).unwrap_err().contains("already been consumed"));

        let binding = TransportIdentityBinding::to_player(key);
        assert!(binding.mismatch(&other.to_base64()).unwrap_err().contains("does not match"));
        assert!(binding.mismatch(&key.to_base64()).is_err(), "a refused login spends it as well");
        assert!(TransportIdentityBinding::to_player(key).mismatch("bm90IGEga2V5").is_err());

        let binding = TransportIdentityBinding::to_player(key);
        assert_eq!(binding.accept_forwarded_identity(), Ok(()));
        assert!(!binding.is_pending());
        assert!(binding.accept_forwarded_identity().unwrap_err().contains("already been consumed"));
    }

    #[test]
    fn keeps_the_key_across_restarts() {
        let directory = std::env::temp_dir().join(format!("geyserite-identity-{:016x}", rand::random::<u64>()));
        let path = directory.join("nethernet").join("identity.pem");
        let created = OperatorIdentity::load_or_create(&path, "a").unwrap();
        let loaded = OperatorIdentity::load_or_create(&path, "b").unwrap();
        assert_eq!(created.public_key(), loaded.public_key());
        assert_eq!(std::fs::read_dir(path.parent().unwrap()).unwrap().count(), 1, "no temporary file stays");

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode(&path), 0o600);
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
            OperatorIdentity::load_or_create(&path, "a").unwrap();
            assert_eq!(mode(&path), 0o600);

            let link = directory.join("link.pem");
            std::os::unix::fs::symlink(&path, &link).unwrap();
            assert!(OperatorIdentity::load_or_create(&link, "a").is_err());
        }

        std::fs::write(&path, "not a key").unwrap();
        assert!(OperatorIdentity::load_or_create(&path, "a").is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "not a key", "a damaged key is left alone");
        std::fs::remove_dir_all(&directory).unwrap();
    }
}
