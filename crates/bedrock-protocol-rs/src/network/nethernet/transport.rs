//! This side of a WebRTC connection a client opens.

use std::net::SocketAddr;
use std::time::{Duration, Instant};

use str0m::config::{DtlsCert, DtlsVersion, Fingerprint};
use str0m::{Candidate, IceCreds, Rtc};

use super::names::LongNames;
use super::{MAX_ADVERTISED_MESSAGE_SIZE, MAX_QUEUED_BYTES};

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
    let mut rtc = config.build(Instant::now());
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
    Ok(Link { rtc, names })
}
