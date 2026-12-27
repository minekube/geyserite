//! This side of a WebRTC connection a client opens.
//!
//! No Java counterpart: Java uses libdatachannel, which keeps its own time and sockets.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use str0m::config::{DtlsCert, DtlsVersion, Fingerprint};
use str0m::net::{Protocol, Receive, Transmit};
use str0m::{Candidate, IceCreds, Input, Rtc, RtcError};

use super::dtls::{self, Unsent};
use super::mux::{Datagram, Route};
use super::names::LongNames;
use super::{MAX_ADVERTISED_MESSAGE_SIZE, MAX_QUEUED_BYTES};
use crate::network::traffic::Traffic;

/// How both sides know each other.
pub(in crate::network) struct Parties {
    pub local: IceCreds,
    /// Made up for this connection if there is none.
    pub certificate: Option<DtlsCert>,
    pub remote: IceCreds,
    /// Of the certificate the client will present.
    pub fingerprint: Fingerprint,
    /// Whether this side opens the DTLS connection.
    pub dtls_active: bool,
}

/// A connection, and what its checks have to be translated with, if anything.
pub(in crate::network) struct Link {
    pub rtc: Rtc,
    pub names: Option<LongNames>,
    pub unsent: Unsent,
}

/// A connection on the shared port.
pub(in crate::network) struct Wire {
    pub rtc: Rtc,
    names: Option<LongNames>,
    unsent: Unsent,
    pub route: Route,
    datagrams: small_queue::Receiver<Datagram>,
    /// This side of each address family, see [`super::mux::local_side`].
    local: Vec<SocketAddr>,
    /// Each datagram counts as a packet.
    traffic: Arc<Traffic>,
}

impl Wire {
    pub fn new(
        link: Link,
        route: Route,
        datagrams: small_queue::Receiver<Datagram>,
        local: Vec<SocketAddr>,
        traffic: Arc<Traffic>,
    ) -> Self {
        Self { rtc: link.rtc, names: link.names, unsent: link.unsent, route, datagrams, local, traffic }
    }

    /// Waits for the next datagram of the client. `None` once there will be no more.
    pub async fn next(&mut self) -> Option<Datagram> {
        let datagram = self.datagrams.recv().await?;
        self.traffic.received.add(datagram.contents.len(), 0, 1);
        Some(datagram)
    }

    pub async fn transmit(&mut self, datagram: &Transmit) {
        self.unsent.on_sent(&datagram.contents);
        let translated = self.names.as_ref().and_then(|names| names.leaving(&datagram.contents));
        let contents = translated.as_deref().unwrap_or(&datagram.contents);
        self.traffic.sent.add(contents.len(), 0, 1);
        self.route.send(contents, datagram.destination).await;
    }

    pub fn receive(&mut self, datagram: Datagram) -> Result<(), RtcError> {
        let Datagram { source, relay, mut contents } = datagram;
        if let Some(names) = self.names.as_ref().filter(|_| contents[0] < 4) {
            let Some(translated) = names.arriving(&contents) else {
                return Ok(());
            };
            contents = translated.into();
        }
        let Some(&destination) = self.local.iter().find(|local| local.is_ipv4() == source.is_ipv4()) else {
            return Ok(());
        };
        let Ok(received) = Receive::new(Protocol::Udp, source, destination, &contents) else {
            return Ok(()); // Not something WebRTC sends
        };
        let input = Input::Receive(Instant::now(), received);
        if !self.rtc.accepts(&input) {
            return Ok(());
        }
        if contents[0] < 4 {
            self.route.authenticated(source, relay);
        }
        self.rtc.handle_input(input)
    }
}

/// `sides` are where this side is, see [`super::mux::local_side`].
pub(in crate::network) fn answering(sides: &[SocketAddr], parties: Parties) -> Result<Link, String> {
    let (local, remote, names) = LongNames::shorten(parties.local, parties.remote);
    let mut config = Rtc::builder()
        .clear_codecs()
        // What libdatachannel and retail clients speak
        .set_dtls_version(DtlsVersion::Dtls12)
        .set_local_ice_credentials(local)
        .set_sctp_max_message_size(MAX_ADVERTISED_MESSAGE_SIZE as u32)
        // The channel gives up at the limit itself, and the countdown bytes come on top
        .set_sctp_max_buffered_amount(MAX_QUEUED_BYTES * 2)
        .set_stats_interval(Some(Duration::from_secs(1)));
    if let Some(certificate) = parties.certificate {
        config = config.set_dtls_cert(certificate);
    }
    let (mut rtc, unsent) = dtls::build(config, Instant::now());
    for side in sides {
        rtc.add_local_candidate(Candidate::host(*side, "udp").map_err(|error| error.to_string())?);
    }
    let mut api = rtc.direct_api();
    api.set_ice_controlling(false);
    api.set_remote_ice_credentials(remote);
    api.set_remote_fingerprint(parties.fingerprint);
    api.start_dtls(parties.dtls_active).map_err(|error| error.to_string())?;
    // Clients open the association whichever side opened DTLS
    api.start_sctp(false);
    Ok(Link { rtc, names, unsent })
}
