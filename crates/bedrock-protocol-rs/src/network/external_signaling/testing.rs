//! What the tests of this module share.

use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tracing::Level;

use super::admission::issuing::Credentials;
use super::admission::{audience, AdmissionKey, Claims};
use super::diagnostics::Target;
use super::host::Host;
use super::host_identity::{fingerprint, HostIdentity};
use super::log::LogSink;
use super::profile::Family;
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
        let client = Client { ufrag: remote_ufrag.to_owned(), password: "p".repeat(32), digest: [0; 32] };
        self.seal(&to.host.incarnation, &client, login, ttl)
    }

    fn seal(&self, incarnation: &str, client: &Client, login: IdentityPublicKey, ttl: u64) -> Credentials {
        let audience = audience(incarnation);
        let claims = client.claims(self.0.binding(&audience, &login), rand::random::<u64>().max(1), ttl);
        self.0.seal(&audience, &client.ufrag, &claims.write(), rand::random())
    }

    /// Lets a check of the provider in, which is called `attempt`.
    pub fn check(&self, to: &Host, offer: &str, attempt: [u8; 16], (target, candidates): (Target, u64), ttl: u64) -> Credentials {
        let client = Client::of(offer);
        let (profile, family, endpoint) = match target {
            Target::Endpoint(endpoint) => (1, Family::of(endpoint.ip()), endpoint),
            Target::Assisted(Family::V4) => (2, Family::V4, ([0; 4], 0).into()),
            Target::Assisted(Family::V6) => (2, Family::V6, ([0u16; 8], 0).into()),
        };
        let mut claims = client.claims(attempt, 0, ttl);
        claims.diagnostic = Sha256::digest(offer).to_vec();
        claims.diagnostic.extend(candidates.to_be_bytes());
        claims.diagnostic.push(if family == Family::V6 { profile | 0x80 } else { profile });
        claims.diagnostic.extend(match endpoint.ip() {
            IpAddr::V4(ip) => [&[0; 12][..], &ip.octets()].concat(),
            IpAddr::V6(ip) => ip.octets().to_vec(),
        });
        claims.diagnostic.extend(endpoint.port().to_be_bytes());
        self.0.seal(&audience(&to.incarnation), &client.ufrag, &claims.write(), rand::random())
    }

    /// What a provider answers an offer with, without asking the host.
    pub fn answer(&self, to: &Arrivals, offer: &str, login: IdentityPublicKey, ttl: u64) -> String {
        let endpoint = SocketAddr::new([127, 0, 0, 1].into(), to.host.mux.port());
        self.answer_for(&to.host.incarnation, &to.host.identity.fingerprint, &[endpoint], offer, login, ttl)
    }

    pub fn answer_for(
        &self,
        incarnation: &str,
        host_fingerprint: &str,
        endpoints: &[SocketAddr],
        offer: &str,
        login: IdentityPublicKey,
        ttl: u64,
    ) -> String {
        answering_with(&self.seal(incarnation, &Client::of(offer), login, ttl), host_fingerprint, endpoints)
    }
}

/// The part of an offer a provider seals.
struct Client {
    ufrag: String,
    password: String,
    digest: [u8; 32],
}

impl Client {
    fn of(offer: &str) -> Self {
        let attribute = |name: &str| offer.lines().find_map(|line| line.strip_prefix(name)).unwrap().to_owned();
        let digest = attribute("a=fingerprint:sha-256 ");
        let digest: Vec<u8> = digest.split(':').map(|byte| u8::from_str_radix(byte, 16).unwrap()).collect();
        assert_eq!(fingerprint(&digest), attribute("a=fingerprint:"));
        Self { ufrag: attribute("a=ice-ufrag:"), password: attribute("a=ice-pwd:"), digest: digest.try_into().unwrap() }
    }

    fn claims(&self, identity_binding: [u8; 16], network_id: u64, ttl: u64) -> Claims {
        Claims {
            expires_at: (unix_millis() + ttl) / 1000 * 1000,
            fingerprint: self.digest,
            sctp_port: 5000,
            max_message_size: 262_144,
            identity_binding,
            network_id,
            ice_password: self.password.clone(),
            diagnostic: Vec::new(),
        }
    }
}

/// What the provider answers an offer with that it sealed credentials for.
pub fn answering_with(issued: &Credentials, host_fingerprint: &str, endpoints: &[SocketAddr]) -> String {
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

/// How a provider asks a host to help with a join.
pub fn assisted_join(
    to: &Host,
    id: &str,
    offer: &str,
    login: Option<IdentityPublicKey>,
    side: &Credentials,
    expires_at: u64,
) -> Value {
    let mut join = json!({
        "kind": "assisted-join",
        "version": 1,
        "id": id,
        "instanceId": "host_01",
        "generation": 7,
        "incarnation": to.incarnation,
        "keyId": "K001",
        "hostFingerprint": to.identity.fingerprint,
        "expiresAt": expires_at,
        "networkId": if login.is_some() { "18446744073709551615" } else { "0" },
        "localUfrag": side.ufrag,
        "localPassword": side.password,
        "offer": offer,
    });
    if let Some(login) = login {
        join["cpk"] = login.to_base64().into();
    }
    join
}
