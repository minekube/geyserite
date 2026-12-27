//! What encrypts a connection, for a WebRTC library that is made for calls.
//!
//! No Java counterpart: Java uses libdatachannel, which has neither of the two problems below.

use std::cell::Cell;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock};
use std::time::Instant;

use str0m::config::{CryptoProvider, DtlsCert, DtlsVersion};
use str0m::crypto::dtls::{DtlsImplError, DtlsInstance, DtlsOutput, DtlsProvider, ProtocolVersion};
use str0m::crypto::{from_feature_flags, CryptoError};
use str0m::RtcConfig;

/// How many encrypted packets may wait to be sent. The library takes each of them out again at once, so more
/// than this would never be on its way sooner.
const MOST_UNSENT: usize = 16;

/// Counts the encrypted packets that the library holds.
#[derive(Debug, Clone, Default)]
pub(in crate::network) struct Unsent(Arc<AtomicUsize>);

impl Unsent {
    /// Has to be called for every packet the library gives out.
    pub fn on_sent(&self, packet: &[u8]) {
        // The others are STUN, see RFC 7983
        if packet.first().is_some_and(|first| (20..64).contains(first)) {
            self.0.fetch_sub(1, Ordering::Relaxed);
        }
    }
}

thread_local! {
    /// The one that the next connection takes. The library has no place to hand it over.
    static NEXT: Cell<Option<Unsent>> = const { Cell::new(None) };
}

/// Builds a connection that only has data channels. What it holds is counted.
pub(super) fn build(config: RtcConfig, now: Instant) -> (str0m::Rtc, Unsent) {
    static PROVIDER: LazyLock<Arc<CryptoProvider>> =
        LazyLock::new(|| Arc::new(CryptoProvider { dtls_provider: &DataOnly, ..from_feature_flags() }));
    let unsent = Unsent::default();
    NEXT.set(Some(unsent.clone()));
    let rtc = config.set_crypto_provider(PROVIDER.clone()).build(now);
    NEXT.set(None);
    (rtc, unsent)
}

#[derive(Debug)]
struct DataOnly;

impl DtlsProvider for DataOnly {
    fn generate_certificate(&self) -> Option<DtlsCert> {
        usual().generate_certificate()
    }

    fn new_dtls(
        &self,
        certificate: &DtlsCert,
        now: Instant,
        version: DtlsVersion,
        mtu: Option<usize>,
    ) -> Result<Box<dyn DtlsInstance>, CryptoError> {
        let dtls = usual().new_dtls(certificate, now, version, mtu)?;
        Ok(Box::new(DataOnlyDtls { dtls, unsent: NEXT.take().unwrap_or_default() }))
    }
}

fn usual() -> &'static dyn DtlsProvider {
    static USUAL: LazyLock<&'static dyn DtlsProvider> = LazyLock::new(|| from_feature_flags().dtls_provider);
    *USUAL
}

#[derive(Debug)]
struct DataOnlyDtls {
    dtls: Box<dyn DtlsInstance>,
    unsent: Unsent,
}

impl DtlsInstance for DataOnlyDtls {
    fn poll_output<'a>(&mut self, buffer: &'a mut [u8]) -> DtlsOutput<'a> {
        let output = self.dtls.poll_output(buffer);
        match output {
            // The keys for audio and video, of which there is none. The library would keep ciphers for them.
            // This asks for the next output, as the library itself does after a packet.
            DtlsOutput::KeyingMaterial(..) => return DtlsOutput::Timeout(Instant::now()),
            DtlsOutput::Packet(_) => _ = self.unsent.0.fetch_add(1, Ordering::Relaxed),
            _ => {}
        }
        output
    }

    /// Takes nothing while enough packets wait. Otherwise the library encrypts all that the window of SCTP
    /// allows, hundreds of KB, before it gives out the first packet, and keeps room for as many afterwards.
    /// It offers the data again after the next packet.
    fn send_application_data(&mut self, data: &[u8]) -> Result<usize, DtlsImplError> {
        if self.unsent.0.load(Ordering::Relaxed) >= MOST_UNSENT {
            return Ok(0);
        }
        self.dtls.send_application_data(data)
    }

    fn set_active(&mut self, active: bool) {
        self.dtls.set_active(active);
    }

    fn handle_packet(&mut self, packet: &[u8]) -> Result<(), DtlsImplError> {
        self.dtls.handle_packet(packet)
    }

    fn handle_timeout(&mut self, now: Instant) -> Result<(), DtlsImplError> {
        self.dtls.handle_timeout(now)
    }

    fn is_active(&self) -> bool {
        self.dtls.is_active()
    }

    fn protocol_version(&self) -> Option<ProtocolVersion> {
        self.dtls.protocol_version()
    }

    fn is_closing(&self) -> bool {
        self.dtls.is_closing()
    }

    fn is_closed(&self) -> bool {
        self.dtls.is_closed()
    }

    fn close(&mut self) -> Result<(), DtlsImplError> {
        self.dtls.close()
    }
}

#[cfg(test)]
mod tests {
    use std::net::SocketAddr;
    use std::time::Duration;

    use str0m::channel::ChannelConfig;
    use str0m::config::Fingerprint;
    use str0m::net::{Protocol, Receive};
    use str0m::{Candidate, Event, IceCreds, Input, Output, Rtc};

    use super::*;

    struct Side {
        rtc: Rtc,
        unsent: Unsent,
        address: SocketAddr,
        received: usize,
        is_open: bool,
        most_unsent: usize,
        to_send: Vec<Vec<u8>>,
        sent: usize,
        lost: usize,
    }

    impl Side {
        fn new(port: u16, now: Instant) -> Self {
            let config = Rtc::builder().clear_codecs().set_dtls_version(DtlsVersion::Dtls12);
            let (mut rtc, unsent) = build(config, now);
            let address = SocketAddr::from(([127, 0, 0, 1], port));
            rtc.add_local_candidate(Candidate::host(address, "udp").unwrap());
            Self {
                rtc,
                unsent,
                address,
                received: 0,
                is_open: false,
                most_unsent: 0,
                to_send: Vec::new(),
                sent: 0,
                lost: 0,
            }
        }

        fn meet(&mut self, other: &mut Self, opens: bool) {
            self.rtc.add_remote_candidate(Candidate::host(other.address, "udp").unwrap());
            let theirs = other.rtc.direct_api();
            let IceCreds { ufrag, pass } = theirs.local_ice_credentials();
            let Fingerprint { hash_func, bytes } = theirs.local_dtls_fingerprint().clone();
            let mut ours = self.rtc.direct_api();
            ours.set_ice_controlling(opens);
            ours.set_remote_ice_credentials(IceCreds { ufrag, pass });
            ours.set_remote_fingerprint(Fingerprint { hash_func, bytes });
            ours.start_dtls(opens).unwrap();
            ours.start_sctp(opens);
        }

        fn poll(&mut self) {
            loop {
                match self.rtc.poll_output().unwrap() {
                    Output::Timeout(_) => return,
                    Output::Transmit(packet) => {
                        self.most_unsent = self.most_unsent.max(self.unsent.0.load(Ordering::Relaxed));
                        self.unsent.on_sent(&packet.contents);
                        self.to_send.push(packet.contents.to_vec());
                    }
                    Output::Event(Event::ChannelOpen(..)) => self.is_open = true,
                    Output::Event(Event::ChannelData(data)) => {
                        assert!(data.data.iter().all(|byte| *byte == 7));
                        self.received += data.data.len();
                    }
                    Output::Event(_) => {}
                }
            }
        }
    }

    #[test]
    fn much_data_arrives_although_few_packets_wait_and_some_are_lost() {
        let mut now = Instant::now();
        let (mut client, mut server) = (Side::new(1000, now), Side::new(2000, now));
        client.meet(&mut server, true);
        server.meet(&mut client, false);
        let channel = client.rtc.direct_api().create_data_channel(ChannelConfig::default());
        let mut to_write = 200;
        for _ in 0..20_000 {
            now += Duration::from_millis(5);
            exchange(&mut client, &mut server, now);
            exchange(&mut server, &mut client, now);
            while client.is_open && to_write > 0 {
                if !client.rtc.channel(channel).unwrap().write(true, &[7; 10_000]).unwrap() {
                    break;
                }
                to_write -= 1;
            }
            if server.received == 2_000_000 {
                break;
            }
        }
        assert_eq!((to_write, server.received), (0, 2_000_000));
        // It was reached, so there was more to send than that
        assert_eq!(client.most_unsent, MOST_UNSENT);
        assert!(client.lost > 0);
        for side in [&mut client, &mut server] {
            side.poll();
            assert_eq!(side.unsent.0.load(Ordering::Relaxed), 0, "every packet was counted once");
        }
    }

    fn exchange(from: &mut Side, to: &mut Side, now: Instant) {
        from.rtc.handle_input(Input::Timeout(now)).unwrap();
        from.poll();
        for packet in std::mem::take(&mut from.to_send) {
            from.sent += 1;
            // Later than that, as the window of SCTP stays small otherwise
            if from.most_unsent == MOST_UNSENT && from.sent.is_multiple_of(20) {
                from.lost += 1;
                continue;
            }
            let received = Receive::new(Protocol::Udp, from.address, to.address, &packet).unwrap();
            to.rtc.handle_input(Input::Receive(now, received)).unwrap();
            // Between two packets, as the task of a connection does
            to.poll();
        }
    }
}
