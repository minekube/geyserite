//! What the tests of this module share.

use std::sync::{Arc, Mutex};

use serde_json::Value;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tracing::Level;

use super::admission::issuing::Credentials;
use super::admission::{audience, AdmissionKey, Claims};
use super::host::Host;
use super::host_identity::{fingerprint, HostIdentity};
use super::log::LogSink;
use super::state_store::StateStore;
use super::unix_millis;
use crate::network::nethernet::tests::SOON;
use crate::network::nethernet::{IdentityPublicKey, UdpMux};
use crate::network::{Connection, IpRangeSet};

/// A file of the reference vectors every implementation of the protocol is tested with.
pub fn fixture(name: &str) -> Value {
    let path = format!("{}/tests/fixtures/external-signaling/{name}.json", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

/// Keeps what an operator would read.
#[derive(Clone, Default)]
pub struct Logged(Arc<Mutex<Vec<(Level, String)>>>);

impl Logged {
    pub fn sink(&self) -> LogSink {
        let logged = self.0.clone();
        Arc::new(move |level, message| logged.lock().unwrap().push((level, message)))
    }

    pub fn take(&self) -> Vec<(Level, String)> {
        std::mem::take(&mut self.0.lock().unwrap())
    }

    /// The messages of one level that contain a text.
    pub fn at(&self, level: Level, part: &str) -> Vec<String> {
        let logged = self.0.lock().unwrap();
        let matching = logged.iter().filter(|(at, message)| *at == level && message.contains(part));
        matching.map(|(_, message)| message.clone()).collect()
    }
}

/// A host on a free port, without a provider.
pub struct Arrivals {
    pub host: Arc<Host>,
    accepted: mpsc::Receiver<Connection>,
    dispatch: JoinHandle<()>,
}

impl Arrivals {
    pub async fn open(bind: &str) -> Self {
        let directory = tempfile::tempdir().unwrap();
        let identity = HostIdentity::load_or_create(&StateStore::open(directory.path()).unwrap()).unwrap();
        let mux = UdpMux::bind(bind.parse().unwrap(), IpRangeSet::default()).unwrap();
        let (accepting, accepted) = mpsc::channel(8);
        let dispatch = tokio::spawn(mux.clone().dispatch());
        Self { host: Host::open(mux, identity, accepting), accepted, dispatch }
    }

    pub async fn accept(&mut self) -> Connection {
        tokio::time::timeout(SOON, self.accepted.recv()).await.expect("the client connects").unwrap()
    }
}

impl Drop for Arrivals {
    fn drop(&mut self) {
        self.dispatch.abort();
    }
}

/// The provider's side of an admission key.
pub struct TestKey(pub AdmissionKey);

impl TestKey {
    pub fn new(id: &str) -> Self {
        use base64::engine::general_purpose::URL_SAFE_NO_PAD;
        use base64::Engine;
        let secret = URL_SAFE_NO_PAD.encode(rand::random::<[u8; 32]>());
        Self(AdmissionKey { id: id.to_owned(), secret, retire_after: u64::MAX })
    }

    pub fn installed(host: &Host) -> Self {
        let key = Self::new("K001");
        host.keys.install(vec![key.0.clone()]).unwrap();
        key
    }

    /// Lets a client in that made up `remote_ufrag`, with certificates and passwords nobody checks.
    pub fn credentials(&self, to: &Arrivals, remote_ufrag: &str, login: IdentityPublicKey, ttl: u64) -> Credentials {
        self.seal(&to.host.incarnation, remote_ufrag, ([0; 32], "p".repeat(32)), login, ttl)
    }

    fn seal(
        &self,
        incarnation: &str,
        remote_ufrag: &str,
        (fingerprint, ice_password): ([u8; 32], String),
        login: IdentityPublicKey,
        ttl: u64,
    ) -> Credentials {
        let audience = audience(incarnation);
        let claims = Claims {
            expires_at: (unix_millis() + ttl) / 1000 * 1000,
            fingerprint,
            sctp_port: 5000,
            max_message_size: 262_144,
            identity_binding: self.0.binding(&audience, &login),
            network_id: rand::random::<u64>().max(1),
            ice_password,
            diagnostic: Vec::new(),
        };
        self.0.seal(&audience, remote_ufrag, &claims.write(), rand::random())
    }

    /// What a provider answers an offer with, without asking the host.
    pub fn answer(&self, to: &Arrivals, offer: &str, login: IdentityPublicKey, ttl: u64) -> String {
        let endpoint = std::net::SocketAddr::new([127, 0, 0, 1].into(), to.host.mux.port());
        self.answer_for(&to.host.incarnation, &to.host.identity.fingerprint, &[endpoint], offer, login, ttl)
    }

    pub fn answer_for(
        &self,
        incarnation: &str,
        host_fingerprint: &str,
        endpoints: &[std::net::SocketAddr],
        offer: &str,
        login: IdentityPublicKey,
        ttl: u64,
    ) -> String {
        let attribute = |name: &str| offer.lines().find_map(|line| line.strip_prefix(name)).unwrap().to_owned();
        let digest = attribute("a=fingerprint:sha-256 ");
        let digest: Vec<u8> = digest.split(':').map(|byte| u8::from_str_radix(byte, 16).unwrap()).collect();
        assert_eq!(fingerprint(&digest), attribute("a=fingerprint:"));
        let client = (digest.try_into().unwrap(), attribute("a=ice-pwd:"));
        let issued = self.seal(incarnation, &attribute("a=ice-ufrag:"), client, login, ttl);
        let candidates: String = endpoints
            .iter()
            .enumerate()
            .map(|(index, endpoint)| {
                let priority = 2_130_706_431 - index * 256;
                format!("a=candidate:{} 1 UDP {priority} {} {} typ host\r\n", index + 1, endpoint.ip(), endpoint.port())
            })
            .collect();
        format!(
            "v=0\r\no=- 1 2 IN IP4 127.0.0.1\r\ns=-\r\nt=0 0\r\nm=application 9 UDP/DTLS/SCTP webrtc-datachannel\r\n\
             c=IN IP4 0.0.0.0\r\na=mid:0\r\na=setup:active\r\na=sctp-port:5000\r\na=max-message-size:262144\r\n\
             a=ice-ufrag:{}\r\na=ice-pwd:{}\r\na=fingerprint:{host_fingerprint}\r\n{candidates}a=end-of-candidates\r\n",
            issued.ufrag, issued.password
        )
    }
}
