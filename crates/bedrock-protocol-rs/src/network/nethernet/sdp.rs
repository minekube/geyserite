//! Reads a client's offer and writes the answer.
//!
//! The answer has the lines and the order libdatachannel gives it, which the Java server uses and
//! retail clients accept.
//!
//! Ported from: org/cloudburstmc/netty/util/nethernet/SdpUtil.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/transport-nethernet/src/main/java/org/cloudburstmc/netty/util/nethernet/SdpUtil.java

use std::collections::HashSet;
use std::fmt::Write;
use std::net::{IpAddr, SocketAddr};

use str0m::IceCreds;
use tracing::{debug, warn};

use super::endpoint::{parse_ip, scope, Scope};
use super::MAX_ADVERTISED_MESSAGE_SIZE;

const CANDIDATE_PREFIX: &str = "a=candidate:";

/// Taken from an offer, far more than a peer gathers.
const MAX_REMOTE_CANDIDATES: usize = 32;

/// How many ports are guessed at for one peer. The offer deciding how many packets leave here is
/// not something a peer should get to choose.
const MAX_INFERRED_CANDIDATES: usize = 8;

/// RFC 8445 section 5.1.2.1 with the server reflexive type preference, below any host.
const TRANSLATED_PRIORITY: u32 = (100 << 24) | (65535 << 8) | 255;

/// The part of an offer a data channel transport needs.
#[derive(Debug, PartialEq, Eq)]
pub(in crate::network) struct Offer {
    pub ice_ufrag: String,
    pub ice_pwd: String,
    /// The hash function and the digest of the certificate the peer will present.
    pub fingerprint: (String, Vec<u8>),
    pub mid: String,
    /// Whether this side opens the DTLS connection.
    pub dtls_active: bool,
    /// The UDP candidates with an IP literal, without the `a=`.
    pub candidates: Vec<String>,
    /// What the client says are its TURN relays, by the address their traffic comes from.
    pub relays: Vec<SocketAddr>,
}

impl Offer {
    pub fn parse(sdp: &str) -> Result<Self, String> {
        if !sdp.starts_with("v=0") {
            return Err("it does not start with v=0".to_owned());
        }
        if !lines(sdp).any(|line| line.starts_with("m=application ") && line.contains("webrtc-datachannel")) {
            return Err("it has no data channel section".to_owned());
        }
        let attribute = |name: &str| {
            lines(sdp).find_map(|line| line.strip_prefix("a=")?.strip_prefix(name)?.strip_prefix(':'))
        };
        let required = |name: &str| attribute(name).ok_or_else(|| format!("it has no {name}"));
        // An actpass offer leaves the role to this side, and RFC 8842 asks for active then
        let dtls_active = match attribute("setup").unwrap_or("actpass") {
            "actpass" | "passive" => true,
            "active" => false,
            _ => return Err("its setup is none of actpass, passive and active".to_owned()),
        };
        Ok(Self {
            ice_ufrag: required("ice-ufrag")?.to_owned(),
            ice_pwd: required("ice-pwd")?.to_owned(),
            fingerprint: fingerprint(required("fingerprint")?).ok_or("its fingerprint is malformed")?,
            mid: attribute("mid").unwrap_or("0").to_owned(),
            dtls_active,
            candidates: lines(sdp)
                .filter(|line| line.starts_with(CANDIDATE_PREFIX))
                .filter(|line| Candidate::of(line).is_some_and(|c| c.udp && c.ip().is_some()))
                .take(MAX_REMOTE_CANDIDATES)
                .map(|line| line["a=".len()..].to_owned())
                .collect(),
            relays: candidates(sdp)
                .filter(|candidate| candidate.kind() == Some("relay"))
                .filter_map(|candidate| candidate.endpoint())
                .take(MAX_REMOTE_CANDIDATES)
                .collect(),
        })
    }
}

/// Where a candidate points and what kind it is.
pub(in crate::network) fn endpoint_of(candidate: &str) -> Option<(SocketAddr, String)> {
    let candidate = Candidate::of(candidate)?;
    Some((candidate.endpoint()?, candidate.kind()?.to_owned()))
}

fn fingerprint(value: &str) -> Option<(String, Vec<u8>)> {
    let (algorithm, digest) = value.split_once(' ')?;
    let bytes = digest
        .split(':')
        .map(|byte| (byte.len() == 2).then(|| u8::from_str_radix(byte, 16).ok())?)
        .collect::<Option<Vec<u8>>>()?;
    Some((algorithm.to_ascii_lowercase(), bytes))
}

/// What an answer says about this side.
pub(super) struct Answer<'a> {
    pub session_id: u32,
    pub fingerprint: &'a [u8],
    pub mid: &'a str,
    pub dtls_active: bool,
    pub ice_ufrag: &'a str,
    pub ice_pwd: &'a str,
    /// The addresses of this host, the most preferred first.
    pub hosts: &'a [SocketAddr],
}

impl Answer<'_> {
    pub fn write(&self) -> String {
        let default = self.hosts.first().copied().unwrap_or(([0, 0, 0, 0], 9).into());
        let family = if default.is_ipv4() { "IP4" } else { "IP6" };
        let digest: Vec<String> = self.fingerprint.iter().map(|byte| format!("{byte:02X}")).collect();
        let mut sdp = format!(
            "v=0\r\n\
             o=rtc {} 0 IN IP4 127.0.0.1\r\n\
             s=-\r\n\
             t=0 0\r\n\
             a=group:BUNDLE {mid}\r\n\
             a=msid-semantic:WMS *\r\n\
             a=ice-options:ice2\r\n\
             a=fingerprint:sha-256 {}\r\n\
             m=application {} UDP/DTLS/SCTP webrtc-datachannel\r\n\
             c=IN {family} {}\r\n\
             a=mid:{mid}\r\n\
             a=sendrecv\r\n\
             a=sctp-port:5000\r\n\
             a=max-message-size:{MAX_ADVERTISED_MESSAGE_SIZE}\r\n\
             a=setup:{}\r\n\
             a=ice-ufrag:{}\r\n\
             a=ice-pwd:{}\r\n",
            self.session_id,
            digest.join(":"),
            default.port(),
            default.ip(),
            if self.dtls_active { "active" } else { "passive" },
            self.ice_ufrag,
            self.ice_pwd,
            mid = self.mid,
        );
        for (index, host) in self.hosts.iter().enumerate() {
            let _ = write!(
                sdp,
                "a=candidate:{} 1 UDP {} {} {} typ host\r\n",
                index + 1,
                host_priority(index),
                host.ip(),
                host.port()
            );
        }
        sdp.push_str("a=end-of-candidates\r\n");
        sdp
    }
}

/// The answer of a host that chose its certificate and names before, with the one way to reach it.
pub(in crate::network) fn answer_from(side: &IceCreds, certificate: &str, endpoint: SocketAddr, kind: &str) -> String {
    let (_, digest) = fingerprint(certificate).expect("this host's own certificate");
    let gathered = Answer {
        session_id: rand::random(),
        fingerprint: &digest,
        mid: "0",
        dtls_active: true,
        ice_ufrag: &side.ufrag,
        ice_pwd: &side.pass,
        hosts: &[],
    };
    let own = format!("a=candidate:1 1 UDP 2130706431 {} {} typ {kind}", expanded(endpoint.ip()), endpoint.port());
    let gathered = gathered.write();
    let before = gathered.strip_suffix("a=end-of-candidates\r\n").expect("every answer ends that way");
    format!("{before}{own}\r\na=end-of-candidates\r\n")
}

/// The first is what libjuice gives a single IPv4 host, each further one takes the next lower
/// local preference.
fn host_priority(index: usize) -> u32 {
    (126 << 24) | ((4095 - index.min(4095) as u32) << 8) | 255
}

/// A candidate line in fields, as far as RFC 5245 section 15.1 fixes them.
struct Candidate<'a> {
    fields: Vec<&'a str>,
    udp: bool,
}

impl<'a> Candidate<'a> {
    fn of(line: &'a str) -> Option<Self> {
        let fields: Vec<&str> = line.split(' ').collect();
        let candidate = line.strip_prefix("a=").unwrap_or(line).starts_with("candidate:");
        (candidate && fields.len() >= 6).then(|| Self {
            udp: fields[2].eq_ignore_ascii_case("udp"),
            fields,
        })
    }

    fn ip(&self) -> Option<IpAddr> {
        parse_ip(self.fields[4])
    }

    fn port(&self) -> &'a str {
        self.fields[5]
    }

    fn endpoint(&self) -> Option<SocketAddr> {
        let port = self.port().parse().ok().filter(|port| *port != 0)?;
        Some(SocketAddr::new(self.ip()?, port))
    }

    /// `host`, `srflx`, `prflx` or `relay`.
    fn kind(&self) -> Option<&'a str> {
        (self.fields.len() >= 8 && self.fields[6] == "typ").then(|| self.fields[7])
    }

    /// Whether this is the endpoint, on any port and transport when it has no port.
    fn is_at(&self, endpoint: &SocketAddr) -> bool {
        self.ip() == Some(endpoint.ip())
            && (endpoint.port() == 0 || (self.udp && self.port() == endpoint.port().to_string()))
    }
}

/// The lines of a description. A trailing empty one makes libwebrtc reject the whole description.
fn lines(sdp: &str) -> impl Iterator<Item = &str> {
    sdp.lines().filter(|line| !line.is_empty())
}

fn candidates(sdp: &str) -> impl Iterator<Item = Candidate<'_>> {
    lines(sdp).filter_map(Candidate::of)
}

fn udp_hosts(sdp: &str) -> Vec<Candidate<'_>> {
    candidates(sdp).filter(|c| c.udp && c.kind() == Some("host")).collect()
}

/// Announces only the endpoints in `allowed`, port 0 for any port.
///
/// An allowed endpoint this host holds narrows the host candidates to it. One it does not hold is
/// the public side of a NAT that forwards to the media port here, and is announced as a server
/// reflexive candidate. When nothing could be announced, every candidate stays.
pub(super) fn with_advertised_candidates(sdp: &str, allowed: &[SocketAddr]) -> String {
    if allowed.is_empty() {
        return sdp.to_owned();
    }
    let (held, foreign): (Vec<SocketAddr>, Vec<SocketAddr>) = allowed
        .iter()
        .partition(|endpoint| candidates(sdp).any(|candidate| candidate.is_at(endpoint)));
    let is_held = |candidate: &Candidate| held.iter().any(|endpoint| candidate.is_at(endpoint));

    // A held host is the more honest base for a translation, so it goes first for its family
    let mut hosts = udp_hosts(sdp);
    hosts.sort_by_key(|host| !is_held(host));
    let translated = translated_candidates(&hosts, &foreign, HashSet::new(), false);
    if held.is_empty() && translated.is_empty() {
        warn!(
            "None of the gathered ICE candidates match the advertised addresses {allowed:?}, \
             announcing all of them instead"
        );
        return sdp.to_owned();
    }
    let dropped = |line: &str| {
        !held.is_empty()
            && Candidate::of(line).is_none_or(|candidate| {
                !matches!(candidate.kind(), Some("srflx" | "prflx" | "relay")) && !is_held(&candidate)
            })
    };
    rewrite(sdp, dropped, &translated)
}

/// Announces only the PROXY protocol relays in front of the media port, so that clients neither reach
/// nor learn the addresses of this host. A relay needs a host candidate of its family to be announced.
pub(super) fn with_relayed_candidates(sdp: &str, relays: &[SocketAddr]) -> String {
    let translated = translated_candidates(&udp_hosts(sdp), relays, HashSet::new(), true);
    if translated.is_empty() {
        warn!(
            "None of the relays {relays:?} can be announced from the gathered ICE candidates, so the answer names none"
        );
    }
    rewrite(sdp, |_| true, &translated)
}

/// Adds each endpoint no UDP candidate announces yet, port 0 taking the media port.
pub(super) fn with_added_endpoints(sdp: &str, endpoints: &[SocketAddr]) -> String {
    let present = candidates(sdp)
        .filter(|candidate| candidate.udp)
        .filter_map(|candidate| Some((candidate.ip()?, candidate.port().to_owned())))
        .collect();
    let translated = translated_candidates(&udp_hosts(sdp), endpoints, present, false);
    if translated.is_empty() {
        return sdp.to_owned();
    }
    rewrite(sdp, |_| false, &translated)
}

/// The description without the candidates `dropped` picks, and with `added` ending the block.
fn rewrite(sdp: &str, dropped: impl Fn(&str) -> bool, added: &[String]) -> String {
    let mut out: Vec<&str> = lines(sdp)
        .filter(|line| !line.starts_with(CANDIDATE_PREFIX) || !dropped(line))
        .collect();
    // Additions join the end of the candidate block, ahead of end-of-candidates
    let first_block = lines(sdp)
        .skip_while(|line| !line.starts_with(CANDIDATE_PREFIX))
        .take_while(|line| line.starts_with(CANDIDATE_PREFIX))
        .filter(|line| !dropped(line))
        .count();
    let before = lines(sdp).take_while(|line| !line.starts_with(CANDIDATE_PREFIX)).count();
    let at = before + first_block;
    out.splice(at..at, added.iter().map(String::as_str));
    out.iter().flat_map(|line| [*line, "\r\n"]).collect()
}

/// A server reflexive candidate for every foreign endpoint, based on the first host candidate of
/// the same family. One per address and port, since every interface shares the socket. `hide_base`
/// keeps the address of that host out of it.
fn translated_candidates(
    hosts: &[Candidate],
    foreign: &[SocketAddr],
    mut present: HashSet<(IpAddr, String)>,
    hide_base: bool,
) -> Vec<String> {
    let mut translated = Vec::new();
    for endpoint in foreign {
        for host in hosts {
            let port = match endpoint.port() {
                0 => host.port().to_owned(),
                port => port.to_string(),
            };
            let same_family = host.ip().is_some_and(|ip| ip.is_ipv4() == endpoint.is_ipv4());
            if !same_family || !present.insert((endpoint.ip(), port.clone())) {
                continue;
            }
            let index = translated.len() as u32;
            let (base, base_port) = match (hide_base, endpoint.is_ipv4()) {
                (false, _) => (host.fields[4], host.port()),
                (true, true) => ("0.0.0.0", "0"),
                (true, false) => ("::", "0"),
            };
            translated.push(format!(
                "{CANDIDATE_PREFIX}{} 1 {} {} {} {port} typ srflx raddr {base} rport {base_port}",
                80_000_000 + index,
                host.fields[2],
                TRANSLATED_PRIORITY - (index << 8),
                expanded(endpoint.ip()),
            ));
        }
    }
    translated
}

/// An address as Java writes it, which leaves IPv6 zeros in place.
pub(in crate::network) fn expanded(address: IpAddr) -> String {
    match address {
        IpAddr::V4(address) => address.to_string(),
        IpAddr::V6(address) => address.segments().map(|segment| format!("{segment:x}")).join(":"),
    }
}

/// Whether a description holds a host candidate at an address a peer elsewhere could reach.
pub(super) fn has_routable_host_candidate(sdp: &str) -> bool {
    candidates(sdp)
        .filter(|candidate| candidate.kind() == Some("host"))
        .filter_map(|candidate| candidate.ip())
        .any(|address| scope(address) == Scope::Public)
}

/// Candidates for the address a peer signaled from, one per port it gathered locally.
///
/// A peer that holds no reflexive candidate offers nothing a host on another network can reach.
/// Its public address is known anyway, because it just made an HTTP request from it, and consumer
/// NATs usually keep the port a socket already uses.
pub(super) fn inferred_peer_candidates(offer: &str, signaled_from: IpAddr) -> Vec<String> {
    if scope(signaled_from) != Scope::Public {
        return Vec::new();
    }
    let mut ports: Vec<&str> = Vec::new();
    for candidate in candidates(offer) {
        match candidate.kind() {
            None => continue,
            // The peer can already be reached without guessing
            Some(kind) if kind != "host" => return Vec::new(),
            Some(_) => {
                let port = candidate.port();
                if candidate.udp && ports.len() < MAX_INFERRED_CANDIDATES && !ports.contains(&port) {
                    ports.push(port);
                }
            }
        }
    }
    debug!("Guessing at {} ports of a peer without a public candidate", ports.len());
    let line = |(index, port): (usize, &&str)| {
        format!(
            "candidate:{} 1 UDP 1677721855 {signaled_from} {port} typ srflx raddr 0.0.0.0 rport 0",
            90_000_000 + index
        )
    };
    ports.iter().enumerate().map(line).collect()
}

#[cfg(test)]
mod tests {
    //! The descriptions are those of Java's SdpUtilTest, the answer was captured from the Java server.

    use super::*;

    const GATHERED: &str = "v=0\r\n\
        a=candidate:1 1 udp 2130706431 10.88.0.4 19135 typ host\r\n\
        a=candidate:2 1 udp 2130706431 172.17.0.2 19135 typ host\r\n\
        a=candidate:3 1 udp 2130706431 fd7a::1 19135 typ host\r\n\
        a=candidate:4 1 tcp 2130706431 10.88.0.4 9 typ host tcptype active\r\n\
        a=end-of-candidates\r\n\
        m=application 9 UDP/DTLS/SCTP webrtc-datachannel\r\n";
    const TRANSLATED: &str =
        "a=candidate:80000000 1 udp 1694498815 203.0.113.99 19135 typ srflx raddr 10.88.0.4 rport 19135\r\n";
    const HOST_ONLY_OFFER: &str = "v=0\r\n\
        a=candidate:1 1 udp 2122194687 192.168.1.76 55473 typ host\r\n\
        a=candidate:2 1 udp 2122129151 100.64.0.10 55472 typ host\r\n\
        a=candidate:3 1 tcp 2122063615 10.7.0.2 9 typ host tcptype active\r\n\
        m=application 9 UDP/DTLS/SCTP webrtc-datachannel\r\n";

    fn endpoints(values: &[&str]) -> Vec<SocketAddr> {
        values
            .iter()
            .map(|value| super::super::endpoint::parse_endpoint(value).unwrap())
            .collect()
    }

    fn advertised(values: &[&str]) -> String {
        with_advertised_candidates(GATHERED, &endpoints(values))
    }

    fn translated_in(sdp: &str) -> usize {
        sdp.matches(" typ srflx ").count()
    }

    #[test]
    fn answers_as_the_java_server_does() {
        let answer = Answer {
            session_id: 638500590,
            fingerprint: &[0xC7, 0x99, 0x2A],
            mid: "0",
            dtls_active: true,
            ice_ufrag: "JP9P",
            ice_pwd: "ybKvenAN769uWJ/56ly7vx",
            hosts: &endpoints(&["192.168.107.3:19140"]),
        };
        assert_eq!(
            answer.write(),
            "v=0\r\n\
             o=rtc 638500590 0 IN IP4 127.0.0.1\r\n\
             s=-\r\n\
             t=0 0\r\n\
             a=group:BUNDLE 0\r\n\
             a=msid-semantic:WMS *\r\n\
             a=ice-options:ice2\r\n\
             a=fingerprint:sha-256 C7:99:2A\r\n\
             m=application 19140 UDP/DTLS/SCTP webrtc-datachannel\r\n\
             c=IN IP4 192.168.107.3\r\n\
             a=mid:0\r\n\
             a=sendrecv\r\n\
             a=sctp-port:5000\r\n\
             a=max-message-size:262144\r\n\
             a=setup:active\r\n\
             a=ice-ufrag:JP9P\r\n\
             a=ice-pwd:ybKvenAN769uWJ/56ly7vx\r\n\
             a=candidate:1 1 UDP 2114977791 192.168.107.3 19140 typ host\r\n\
             a=end-of-candidates\r\n"
        );
    }

    #[test]
    fn reads_an_offer() {
        let sdp = "v=0\r\n\
            a=fingerprint:sha-256 88:F0:05\r\n\
            m=application 58479 UDP/DTLS/SCTP webrtc-datachannel\r\n\
            a=mid:data\r\n\
            a=setup:actpass\r\n\
            a=ice-ufrag:G4fN\r\n\
            a=ice-pwd:UVwxiGV7CMCIPm6hQNFE9R\r\n\
            a=candidate:1 1 UDP 2114977791 192.168.107.3 58479 typ host\r\n\
            a=candidate:2 1 tcp 2122063615 10.7.0.2 9 typ host tcptype active\r\n\
            a=candidate:3 1 udp 2130706431 a1b2c3d4.local 5000 typ host\r\n\
            a=candidate:4 1 udp 16777215 93.184.216.34 49152 typ relay raddr 0.0.0.0 rport 0\r\n";
        let offer = Offer::parse(sdp).unwrap();
        assert_eq!(
            offer,
            Offer {
                ice_ufrag: "G4fN".to_owned(),
                ice_pwd: "UVwxiGV7CMCIPm6hQNFE9R".to_owned(),
                fingerprint: ("sha-256".to_owned(), vec![0x88, 0xF0, 0x05]),
                mid: "data".to_owned(),
                dtls_active: true,
                candidates: vec![
                    "candidate:1 1 UDP 2114977791 192.168.107.3 58479 typ host".to_owned(),
                    "candidate:4 1 udp 16777215 93.184.216.34 49152 typ relay raddr 0.0.0.0 rport 0".to_owned(),
                ],
                relays: endpoints(&["93.184.216.34:49152"]),
            }
        );
        assert!(!Offer::parse(&sdp.replace("actpass", "active")).unwrap().dtls_active);
        for broken in ["v=0", "a=ice-pwd:", "a=fingerprint:sha-256 88", "m=application"] {
            assert!(Offer::parse(&sdp.replace(broken, "x")).is_err(), "{broken}");
        }
        let flood: String = (0..100)
            .map(|i| format!("a=candidate:{i} 1 udp 1 192.168.1.76 {} typ host\r\n", 50_000 + i))
            .collect();
        assert_eq!(Offer::parse(&format!("{sdp}{flood}")).unwrap().candidates.len(), 32);
    }

    #[test]
    fn announces_an_address_this_host_does_not_hold_on_the_media_port() {
        let expected = GATHERED.replace("a=end-of-candidates", &format!("{TRANSLATED}a=end-of-candidates"));
        assert_eq!(advertised(&["203.0.113.99"]), expected);
        assert_eq!(with_added_endpoints(GATHERED, &endpoints(&["203.0.113.99"])), expected);
    }

    #[test]
    fn narrows_to_the_held_addresses_and_translates_the_rest() {
        let result = advertised(&["172.17.0.2", "203.0.113.99"]);
        assert_eq!(
            result,
            "v=0\r\n\
             a=candidate:2 1 udp 2130706431 172.17.0.2 19135 typ host\r\n\
             a=candidate:80000000 1 udp 1694498815 203.0.113.99 19135 typ srflx raddr 172.17.0.2 rport 19135\r\n\
             a=end-of-candidates\r\n\
             m=application 9 UDP/DTLS/SCTP webrtc-datachannel\r\n"
        );
        let held = advertised(&["10.88.0.4:19135"]);
        assert_eq!(held.matches(CANDIDATE_PREFIX).count(), 1);
        assert!(held.contains("a=candidate:1 "));
    }

    #[test]
    fn keeps_everything_when_nothing_could_be_announced() {
        assert_eq!(advertised(&[]), GATHERED);
        let ipv4_only = "v=0\r\na=candidate:1 1 udp 2130706431 10.88.0.4 19135 typ host\r\n";
        assert_eq!(with_advertised_candidates(ipv4_only, &endpoints(&["2001:db8::1"])), ipv4_only);
        assert_eq!(with_added_endpoints(ipv4_only, &endpoints(&["2001:db8::1"])), ipv4_only);
    }

    #[test]
    fn translates_ports_and_families() {
        let result = advertised(&["[2001:db8::99]:56789", "[2001:0db8:0:0:0:0:0:99]:56789"]);
        assert!(result.contains(" 2001:db8:0:0:0:0:0:99 56789 typ srflx raddr fd7a::1 rport 19135\r\n"));
        assert_eq!(translated_in(&result), 1);

        let result = advertised(&["203.0.113.99:56789", "203.0.113.99:46565"]);
        assert!(result.contains("a=candidate:80000000 1 udp 1694498815 203.0.113.99 56789 "));
        assert!(result.contains("a=candidate:80000001 1 udp 1694498559 203.0.113.99 46565 "));

        // Another port of an address this host holds, also when only TCP has it
        for other in ["10.88.0.4:56789", "10.88.0.4:9"] {
            let result = advertised(&[other]);
            assert_eq!(translated_in(&result), 1, "{other}");
            assert!(result.contains("172.17.0.2"), "{other}");
        }
    }

    #[test]
    fn adds_an_endpoint_once_and_removes_nothing() {
        let add = |value: &str| with_added_endpoints(GATHERED, &endpoints(&[value]));
        assert_eq!(add("10.88.0.4:19135"), GATHERED);
        assert_eq!(add("10.88.0.4"), GATHERED);
        assert!(add("203.0.113.99:40404")
            .contains(" 203.0.113.99 40404 typ srflx raddr 10.88.0.4 rport 19135\r\n"));
    }

    #[test]
    fn relays_hide_the_addresses_of_this_host() {
        let relayed = with_relayed_candidates(GATHERED, &endpoints(&["93.184.216.34:19132", "[2606:4700::1]"]));
        assert_eq!(
            relayed,
            "v=0\r\n\
             a=candidate:80000000 1 udp 1694498815 93.184.216.34 19132 typ srflx raddr 0.0.0.0 rport 0\r\n\
             a=candidate:80000001 1 udp 1694498559 2606:4700:0:0:0:0:0:1 19135 typ srflx raddr :: rport 0\r\n\
             a=end-of-candidates\r\n\
             m=application 9 UDP/DTLS/SCTP webrtc-datachannel\r\n"
        );
        // Also an address of this host, and nothing at all rather than what a relay stands in front of
        let own = with_relayed_candidates(GATHERED, &endpoints(&["10.88.0.4"]));
        assert!(own.contains(" 10.88.0.4 19135 typ srflx raddr 0.0.0.0 rport 0\r\n") && !own.contains("typ host"));
        let ipv4_only = GATHERED.replace("fd7a::1", "10.0.0.9");
        let none = with_relayed_candidates(&ipv4_only, &endpoints(&["2606:4700::1"]));
        assert!(!none.contains(CANDIDATE_PREFIX) && none.contains("a=end-of-candidates"));
    }

    #[test]
    fn never_leaves_a_blank_line() {
        let spaced = GATHERED.replace("a=candidate:2", "\r\na=candidate:2") + "\r\n";
        let result = with_advertised_candidates(&spaced, &endpoints(&["10.88.0.4"]));
        assert!(!result.contains("\r\n\r\n") && result.contains("a=candidate:1 "));
    }

    #[test]
    fn guesses_at_the_ports_of_a_peer_behind_a_nat() {
        let public = "93.184.216.34".parse().unwrap();
        assert_eq!(
            inferred_peer_candidates(HOST_ONLY_OFFER, public),
            [
                "candidate:90000000 1 UDP 1677721855 93.184.216.34 55473 typ srflx raddr 0.0.0.0 rport 0",
                "candidate:90000001 1 UDP 1677721855 93.184.216.34 55472 typ srflx raddr 0.0.0.0 rport 0",
            ]
        );
        for local in ["192.168.1.5", "127.0.0.1", "100.64.0.10", "fd7a:115c:a1e0::1"] {
            assert!(inferred_peer_candidates(HOST_ONLY_OFFER, local.parse().unwrap()).is_empty());
        }
        let reflexive = format!(
            "{HOST_ONLY_OFFER}a=candidate:4 1 udp 1678767103 198.51.100.4 55474 typ srflx raddr 0.0.0.0 rport 0\r\n"
        );
        assert!(inferred_peer_candidates(&reflexive, public).is_empty());
        let flood: String = (0..200)
            .map(|i| format!("a=candidate:{i} 1 udp 1 192.168.1.76 {} typ host\r\n", 50_000 + i))
            .collect();
        assert_eq!(inferred_peer_candidates(&flood, public).len(), 8);
    }

    #[test]
    fn knows_a_host_a_peer_elsewhere_could_reach() {
        let line = |address: &str, rest: &str| format!("a=candidate:1 1 udp 1 {address} 19135 {rest}\r\n");
        assert!(has_routable_host_candidate(&line("93.184.216.34", "typ host")));
        for (address, rest) in [
            ("192.168.1.76", "typ host"),
            ("c0ffee.local", "typ host"),
            ("93.184.216.34", "typ srflx raddr 0.0.0.0 rport 0"),
            ("93.184.216.34", "not-typ host"),
        ] {
            assert!(!has_routable_host_candidate(&line(address, rest)), "{address} {rest}");
        }
    }
}
