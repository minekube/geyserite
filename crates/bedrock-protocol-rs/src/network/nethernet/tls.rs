//! Reads the certificate signaling serves HTTPS with.
//!
//! Ported from: org/cloudburstmc/netty/channel/nethernet/signaling/NetherNetHTTPServerSignaling.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/transport-nethernet/src/main/java/org/cloudburstmc/netty/channel/nethernet/signaling/NetherNetHTTPServerSignaling.java

use std::io;
use std::path::Path;
use std::sync::Arc;

use p12_keystore::{KeyStore, Pkcs12ImportPolicy};
use pkcs8::EncryptedPrivateKeyInfoRef;
use rustls::crypto::ring::{self, kx_group};
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use rustls::ServerConfig;

/// A certificate with its key.
#[derive(Clone)]
pub struct Https(pub(super) Arc<ServerConfig>);

impl Https {
    /// Reads PEM files, the certificate chain with the server's own certificate first.
    pub fn from_pem(chain: &Path, key: &Path, key_password: Option<&str>) -> Result<Self, String> {
        let chain_pem = read(chain, "certificate chain")?;
        let key_pem = read(key, "private key")?;
        let certificates = CertificateDer::pem_slice_iter(&chain_pem)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| error.to_string());
        certificates
            .and_then(|certificates| Self::new(certificates, private_key(&key_pem, key_password)?))
            .map_err(|error| {
                format!(
                    "Cannot use the TLS certificate chain {} with the private key {}: {error}",
                    chain.display(),
                    key.display()
                )
            })
    }

    /// Reads a PKCS12 keystore.
    pub fn from_keystore(file: &Path, password: &str) -> Result<Self, String> {
        let unreadable = |error: String| format!("Cannot read the TLS keystore {}: {error}", file.display());
        let contents = std::fs::read(file).map_err(|error| unreadable(error.to_string()))?;
        let store = KeyStore::from_pkcs12(&contents, password, Pkcs12ImportPolicy::Relaxed)
            .map_err(|error| unreadable(error.to_string()))?;
        let (_, entry) = store.private_key_chain().ok_or_else(|| unreadable("it holds no private key".to_owned()))?;
        let certificates = entry.certs().iter().map(|certificate| certificate.as_der().to_vec().into()).collect();
        Self::new(certificates, PrivatePkcs8KeyDer::from(entry.key().as_der().to_vec()).into()).map_err(unreadable)
    }

    fn new(certificates: Vec<CertificateDer<'static>>, key: PrivateKeyDer<'static>) -> Result<Self, String> {
        // Deprecated because it knows no post-quantum key exchange. The HTTP client depends on ring as
        // well, and with two providers in rustls every other user of it would have to choose one.
        #[expect(deprecated)]
        let mut provider = ring::default_provider();
        // Without secp384r1: rustls prefers it whatever the order here is, but most clients begin with a
        // key for X25519 only, and would need a second hello. TLS 1.3 requires secp256r1 of every client.
        provider.kx_groups = vec![kx_group::X25519, kx_group::SECP256R1];
        ServerConfig::builder_with_provider(Arc::new(provider))
            .with_safe_default_protocol_versions()
            .and_then(|builder| builder.with_no_client_auth().with_single_cert(certificates, key))
            .map(|config| Self(Arc::new(config)))
            .map_err(|error| error.to_string())
    }
}

fn read(file: &Path, what: &str) -> Result<Vec<u8>, String> {
    std::fs::read(file).map_err(|error| match error.kind() {
        io::ErrorKind::NotFound => format!("The TLS {what} {} does not exist", file.display()),
        io::ErrorKind::PermissionDenied => {
            format!("The TLS {what} {} cannot be read with the permissions this server runs with", file.display())
        }
        _ => format!("Cannot read the TLS {what} {}: {error}", file.display()),
    })
}

fn private_key(pem: &[u8], password: Option<&str>) -> Result<PrivateKeyDer<'static>, String> {
    let Some(encrypted) = encrypted_key(pem)? else {
        return PrivateKeyDer::from_pem_slice(pem).map_err(|error| error.to_string());
    };
    let password = password.ok_or("the private key is encrypted, and no password is set")?;
    let decrypted = EncryptedPrivateKeyInfoRef::try_from(encrypted.as_slice())
        .and_then(|key| key.decrypt(password))
        .map_err(|_| "the private key could not be decrypted, the password may be wrong")?;
    Ok(PrivatePkcs8KeyDer::from(decrypted.as_bytes().to_vec()).into())
}

fn encrypted_key(pem: &[u8]) -> Result<Option<Vec<u8>>, String> {
    let Ok(pem) = std::str::from_utf8(pem) else {
        return Ok(None);
    };
    let Some(start) = pem.find("-----BEGIN ENCRYPTED PRIVATE KEY-----") else {
        return Ok(None);
    };
    let (_, contents) = pkcs8::SecretDocument::from_pem(&pem[start..]).map_err(|error| error.to_string())?;
    Ok(Some(contents.as_bytes().to_vec()))
}

/// Ported from: org/cloudburstmc/netty/channel/nethernet/signaling/NetherNetHTTPServerSignalingBuilderTest.java
#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use p12_keystore::{Certificate, EncryptionAlgorithm, MacAlgorithm, PrivateKey, PrivateKeyChain};
    use pkcs8::der::pem::LineEnding;

    /// A certificate for localhost, once ready to serve and once for a client to trust.
    pub fn self_signed() -> (Https, CertificateDer<'static>) {
        let made = rcgen::generate_simple_self_signed(["localhost".to_owned()]).unwrap();
        let certificate = made.cert.der().clone();
        let key = PrivatePkcs8KeyDer::from(made.signing_key.serialize_der()).into();
        (Https::new(vec![certificate.clone()], key).unwrap(), certificate)
    }

    /// The same with an RSA key, which many certificate authorities still sign. Only for tests.
    pub fn rsa_signed() -> (Https, CertificateDer<'static>) {
        let certificate = CertificateDer::from_pem_slice(RSA_CERTIFICATE.as_bytes()).unwrap();
        let key = private_key(RSA_KEY.as_bytes(), None).unwrap();
        (Https::new(vec![certificate.clone()], key).unwrap(), certificate)
    }

    const RSA_CERTIFICATE: &str = include_str!("../../../tests/fixtures/https/rsa-cert.pem");
    const RSA_KEY: &str = include_str!("../../../tests/fixtures/https/rsa-key.pem");
    /// The same key as older tools write it: `BEGIN RSA PRIVATE KEY`
    const OLD_RSA_KEY: &str = include_str!("../../../tests/fixtures/https/rsa-key-pkcs1.pem");

    #[test]
    fn reads_rsa_keys() {
        let folder = tempfile::tempdir().unwrap();
        let (chain, key) = (folder.path().join("chain.pem"), folder.path().join("key.pem"));
        std::fs::write(&chain, RSA_CERTIFICATE).unwrap();
        for pem in [RSA_KEY, OLD_RSA_KEY] {
            std::fs::write(&key, pem).unwrap();
            Https::from_pem(&chain, &key, None).unwrap();
        }

        let der = PrivatePkcs8KeyDer::from_pem_slice(RSA_KEY.as_bytes()).unwrap();
        let der = der.secret_pkcs8_der();
        let encrypted = pkcs8::PrivateKeyInfoRef::try_from(der).unwrap().encrypt("secret").unwrap();
        std::fs::write(&key, encrypted.to_pem("ENCRYPTED PRIVATE KEY", LineEnding::LF).unwrap().as_bytes()).unwrap();
        Https::from_pem(&chain, &key, Some("secret")).unwrap();

        let certificate = CertificateDer::from_pem_slice(RSA_CERTIFICATE.as_bytes()).unwrap();
        std::fs::write(&key, keystore(der, &certificate)).unwrap();
        Https::from_keystore(&key, "secret").unwrap();
    }

    /// A PKCS12 file with the password `secret`
    fn keystore(key: &[u8], certificate: &[u8]) -> Vec<u8> {
        let mut store = KeyStore::new();
        store.add_entry(
            "server",
            p12_keystore::KeyStoreEntry::PrivateKeyChain(PrivateKeyChain::new(
                vec![1],
                PrivateKey::from_der(key).unwrap(),
                [Certificate::from_der(certificate).unwrap()],
            )),
        );
        store
            .writer("secret")
            .encryption_algorithm(EncryptionAlgorithm::PbeWithHmacSha256AndAes256)
            .mac_algorithm(MacAlgorithm::HmacSha256)
            .write()
            .unwrap()
    }

    #[test]
    fn reads_pem_files_and_keystores() {
        let folder = tempfile::tempdir().unwrap();
        let path = |name: &str| folder.path().join(name);
        let made = rcgen::generate_simple_self_signed(["localhost".to_owned()]).unwrap();
        std::fs::write(path("chain.pem"), made.cert.pem()).unwrap();
        std::fs::write(path("key.pem"), made.signing_key.serialize_pem()).unwrap();
        Https::from_pem(&path("chain.pem"), &path("key.pem"), None).unwrap();

        let key = made.signing_key.serialize_der();
        let encrypted = pkcs8::PrivateKeyInfoRef::try_from(key.as_slice()).unwrap().encrypt("secret").unwrap();
        let encrypted = encrypted.to_pem("ENCRYPTED PRIVATE KEY", LineEnding::LF).unwrap();
        std::fs::write(path("encrypted.pem"), encrypted.as_bytes()).unwrap();
        Https::from_pem(&path("chain.pem"), &path("encrypted.pem"), Some("secret")).unwrap();
        for (password, reason) in [(None, "no password is set"), (Some("wrong"), "the password may be wrong")] {
            let refused = Https::from_pem(&path("chain.pem"), &path("encrypted.pem"), password).err().unwrap();
            assert!(refused.contains(reason), "{refused}");
        }

        std::fs::write(path("store.p12"), keystore(&key, made.cert.der())).unwrap();
        Https::from_keystore(&path("store.p12"), "secret").unwrap();
        assert!(Https::from_keystore(&path("store.p12"), "wrong").is_err());
    }

    /// Browsers, OpenSSL and most others offer several groups, but guess X25519.
    #[test]
    fn a_usual_client_needs_no_second_hello() {
        use rustls::client::{ClientSessionMemoryCache, ClientSessionStore, Resumption};
        use rustls::{ClientConfig, ClientConnection, HandshakeKind, NamedGroup, RootCertStore, ServerConnection};

        let (https, certificate) = self_signed();
        let mut roots = RootCertStore::empty();
        roots.add(certificate).unwrap();
        #[expect(deprecated, reason = "it has no post-quantum key exchange")]
        let provider = Arc::new(ring::default_provider());
        let builder = ClientConfig::builder_with_provider(provider).with_safe_default_protocol_versions().unwrap();
        let mut config = builder.with_root_certificates(roots).with_no_client_auth();
        let known = ClientSessionMemoryCache::new(8);
        known.set_kx_hint("localhost".try_into().unwrap(), NamedGroup::X25519);
        config.resumption = Resumption::store(Arc::new(known));

        let mut client = ClientConnection::new(Arc::new(config), "localhost".try_into().unwrap()).unwrap();
        let mut server = ServerConnection::new(https.0).unwrap();
        while client.is_handshaking() || server.is_handshaking() {
            let mut sent = Vec::new();
            client.write_tls(&mut sent).unwrap();
            server.read_tls(&mut sent.as_slice()).unwrap();
            server.process_new_packets().unwrap();
            sent.clear();
            server.write_tls(&mut sent).unwrap();
            client.read_tls(&mut sent.as_slice()).unwrap();
            client.process_new_packets().unwrap();
        }
        assert_eq!(server.handshake_kind(), Some(HandshakeKind::Full));
        assert_eq!(server.negotiated_key_exchange_group().unwrap().name(), NamedGroup::X25519);
    }

    #[test]
    fn names_the_file_that_cannot_be_read() {
        let folder = tempfile::tempdir().unwrap();
        let (chain, key) = (folder.path().join("fullchain.pem"), folder.path().join("privkey.pem"));
        assert!(Https::from_keystore(&key, "").err().unwrap().contains("Cannot read the TLS keystore"));
        std::fs::write(&chain, "chain").unwrap();
        let missing = Https::from_pem(&chain, &key, None).err().unwrap();
        assert_eq!(missing, format!("The TLS private key {} does not exist", key.display()));
        std::fs::write(&key, "key").unwrap();
        let unusable = Https::from_pem(&chain, &key, None).err().unwrap();
        assert!(unusable.contains(&format!("certificate chain {}", chain.display())), "{unusable}");

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&key, std::fs::Permissions::from_mode(0o000)).unwrap();
            if std::fs::read(&key).is_ok() {
                return; // Running as root, which reads it anyway
            }
            let unreadable = Https::from_pem(&chain, &key, None).err().unwrap();
            assert!(unreadable.contains("private key") && unreadable.contains("cannot be read"), "{unreadable}");
        }
    }
}
