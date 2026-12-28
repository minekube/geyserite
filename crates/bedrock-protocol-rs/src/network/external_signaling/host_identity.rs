//! The DTLS certificate of this host, which the provider announces to players.
//!
//! Ported from: org/cloudburstmc/netty/signaling/provider/ProviderHostIdentity.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/external-signaling/src/main/java/org/cloudburstmc/netty/signaling/provider/ProviderHostIdentity.java
//!
//! Ported from: org/cloudburstmc/netty/signaling/admission/NativeHostIdentity.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/external-signaling/src/main/java/org/cloudburstmc/netty/signaling/admission/NativeHostIdentity.java

use std::io;
use std::path::Path;
use std::time::{Duration, SystemTime};

use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivatePkcs8KeyDer};
use rustls::sign::CertifiedKey;
use sha2::{Digest, Sha256};
use str0m::config::DtlsCert;

use super::state_store::{refuse_link, StateStore};

const CERTIFICATE: &str = "host-cert.pem";
const KEY: &str = "host-key.pem";
const MAX_BYTES: u64 = 65536;
const DAY: Duration = Duration::from_secs(24 * 60 * 60);

/// Stays the same across restarts, so that what the provider announced stays true.
#[derive(Clone)]
pub(super) struct HostIdentity {
    pub certificate: DtlsCert,
    /// As a session description names the certificate.
    pub fingerprint: String,
}

impl HostIdentity {
    /// Reads the certificate next to the state, creating it on first use. An existing one is never
    /// replaced.
    pub fn load_or_create(store: &StateStore) -> Result<Self, String> {
        let (certificate, key) = (store.directory().join(CERTIFICATE), store.directory().join(KEY));
        for file in [&certificate, &key] {
            refuse_link(file).map_err(|error| error.to_string())?;
        }
        match (certificate.exists(), key.exists()) {
            (true, true) => {
                #[cfg(unix)]
                std::fs::set_permissions(&key, std::os::unix::fs::PermissionsExt::from_mode(0o600))
                    .map_err(|error| format!("{}: {error}", key.display()))?;
                #[cfg(windows)]
                geyserite_windows::files::restrict_or_warn(&key);
                Self::read(&read(&certificate)?, &read(&key)?)
            }
            (false, false) => {
                let (certificate, key) = generate().map_err(|error| error.to_string())?;
                let identity = Self::read(certificate.as_bytes(), key.as_bytes())?;
                save(store, &certificate, &key)
                    .map_err(|error| format!("could not save the DTLS identity: {error}"))?;
                Ok(identity)
            }
            _ => Err("Incomplete provider DTLS identity: restore the matching host-cert.pem and host-key.pem pair; \
                      refusing to replace existing identity"
                .to_owned()),
        }
    }

    fn read(certificate: &[u8], key: &[u8]) -> Result<Self, String> {
        let certificate =
            CertificateDer::from_pem_slice(certificate).map_err(|error| format!("{CERTIFICATE}: {error}"))?;
        let key = PrivatePkcs8KeyDer::from_pem_slice(key).map_err(|error| format!("{KEY}: {error}"))?;
        let private_key = key.secret_pkcs8_der().to_vec();
        // Java takes RSA as well, but the DTLS library here only signs with ECDSA. The pair is
        // created with ECDSA on both sides, so this is only about one that somebody put there.
        let signing = rustls::crypto::ring::sign::any_ecdsa_type(&key.into()).map_err(|_| {
            format!(
                "Unsupported DTLS certificate key type: {CERTIFICATE} and {KEY} have to be ECDSA with P-256 or P-384"
            )
        })?;
        CertifiedKey::new(vec![certificate.clone()], signing)
            .keys_match()
            .map_err(|_| "Certificate/private key mismatch".to_owned())?;
        Ok(Self {
            fingerprint: fingerprint(&Sha256::digest(&certificate)),
            certificate: DtlsCert { certificate: certificate.to_vec(), private_key },
        })
    }
}

/// Saves the first pair.
fn save(store: &StateStore, certificate: &str, key: &str) -> io::Result<()> {
    let saved = store.replace(KEY, key.as_bytes()).and_then(|()| store.replace(CERTIFICATE, certificate.as_bytes()));
    if saved.is_err() {
        // Half a pair would be refused at every start
        for name in [KEY, CERTIFICATE] {
            let _ = std::fs::remove_file(store.directory().join(name));
        }
    }
    saved
}

/// A certificate's digest as a session description writes it.
pub(super) fn fingerprint(digest: &[u8]) -> String {
    let bytes: Vec<String> = digest.iter().map(|byte| format!("{byte:02X}")).collect();
    format!("sha-256 {}", bytes.join(":"))
}

fn read(file: &Path) -> Result<Vec<u8>, String> {
    let named = |error: io::Error| format!("{}: {error}", file.display());
    if std::fs::metadata(file).map_err(named)?.len() > MAX_BYTES {
        return Err("Oversized PEM identity".to_owned());
    }
    std::fs::read(file).map_err(named)
}

/// A certificate and its key, both as PEM.
fn generate() -> Result<(String, String), rcgen::Error> {
    let key = rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256)?;
    let mut certificate = rcgen::CertificateParams::default();
    certificate.distinguished_name = rcgen::DistinguishedName::new();
    certificate.distinguished_name.push(rcgen::DnType::CommonName, "NetherNet Host");
    let now = SystemTime::now();
    certificate.not_before = (now - DAY).into();
    certificate.not_after = (now + 3650 * DAY).into();
    Ok((certificate.self_signed(&key)?.pem(), key.serialize_pem()))
}

/// Ported from: org/cloudburstmc/netty/signaling/provider/ProviderHostIdentityTest.java
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_restart_keeps_the_identity() {
        let directory = tempfile::tempdir().unwrap();
        let store = StateStore::open(directory.path()).unwrap();
        let first = HostIdentity::load_or_create(&store).unwrap();
        let second = HostIdentity::load_or_create(&store).unwrap();
        assert_eq!(first.fingerprint, second.fingerprint);
        assert_eq!(first.certificate.private_key, second.certificate.private_key);
        assert_eq!(first.fingerprint.len(), "sha-256 ".len() + 32 * 3 - 1);
        assert_eq!(first.fingerprint, first.fingerprint.to_uppercase().replace("SHA", "sha"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(directory.path().join(KEY)).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
    }

    #[test]
    fn half_a_pair_and_a_wrong_pair_are_left_alone() {
        let directory = tempfile::tempdir().unwrap();
        let store = StateStore::open(directory.path()).unwrap();
        let (certificate, key) = (directory.path().join(CERTIFICATE), directory.path().join(KEY));
        std::fs::write(&key, "existing").unwrap();
        assert!(HostIdentity::load_or_create(&store).err().unwrap().starts_with("Incomplete provider DTLS identity"));
        assert_eq!(std::fs::read_to_string(&key).unwrap(), "existing");
        assert!(!certificate.exists());

        std::fs::remove_file(&key).unwrap();
        HostIdentity::load_or_create(&store).unwrap();
        let kept = std::fs::read(&key).unwrap();
        std::fs::write(&certificate, generate().unwrap().0).unwrap();
        assert_eq!(HostIdentity::load_or_create(&store).err().unwrap(), "Certificate/private key mismatch");
        assert_eq!(std::fs::read(&key).unwrap(), kept);
    }

    #[test]
    fn a_pair_of_another_kind_is_named_and_left_alone() {
        let directory = tempfile::tempdir().unwrap();
        let store = StateStore::open(directory.path()).unwrap();
        let (certificate, key) = (directory.path().join(CERTIFICATE), directory.path().join(KEY));
        std::fs::write(&certificate, include_str!("../../../tests/fixtures/https/rsa-cert.pem")).unwrap();
        std::fs::write(&key, include_str!("../../../tests/fixtures/https/rsa-key.pem")).unwrap();
        let refused = HostIdentity::load_or_create(&store).err().unwrap();
        assert!(refused.contains("host-key.pem have to be ECDSA"), "{refused}");
        assert_eq!(std::fs::read_to_string(&key).unwrap(), include_str!("../../../tests/fixtures/https/rsa-key.pem"));
    }

    #[test]
    fn a_pair_that_can_be_saved_only_half_is_not_kept() {
        let directory = tempfile::tempdir().unwrap();
        let store = StateStore::open(directory.path()).unwrap();
        // The certificate can't take the place of a folder
        let blocked = directory.path().join(CERTIFICATE);
        std::fs::create_dir(&blocked).unwrap();
        let (certificate, key) = generate().unwrap();
        assert!(save(&store, &certificate, &key).is_err());
        assert!(!directory.path().join(KEY).exists());
        // Once there is room it starts
        std::fs::remove_dir(&blocked).unwrap();
        assert!(HostIdentity::load_or_create(&store).is_ok());
    }

    #[cfg(unix)]
    #[test]
    fn links_are_refused() {
        let directory = tempfile::tempdir().unwrap();
        let store = StateStore::open(directory.path()).unwrap();
        std::os::unix::fs::symlink("elsewhere", directory.path().join(KEY)).unwrap();
        assert!(HostIdentity::load_or_create(&store).is_err());
        assert!(!directory.path().join(CERTIFICATE).exists());
    }
}
