//! What the tests of this module share.

use std::sync::{Arc, Mutex};

use serde_json::{json, Value};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tracing::Level;

use super::admission::issuing::Credentials;
use super::host::Host;
use super::host_identity::HostIdentity;
use super::log::LogSink;
use super::state_store::StateStore;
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
