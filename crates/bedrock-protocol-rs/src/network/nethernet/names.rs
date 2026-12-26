//! User names of ICE checks that are longer than our ICE library writes them.
//!
//! RFC 8489 allows 508 bytes and tokens of external signaling take most of 256, but the library
//! gives up at 128. It gets short names instead, and every check is translated on its way in and out.
//!
//! No Java counterpart: only our ICE library needs this, Java uses libdatachannel.

use std::sync::Arc;

use hmac::{Hmac, KeyInit, Mac};
use sha1::Sha1;
use str0m::ice::StunMessage;
use str0m::IceCreds;

/// The most the library writes, for both sides' names and the colon between them.
const LIMIT: usize = 128;
const HERE: &str = "here";
const THERE: &str = "there";

const USERNAME: u16 = 0x0006;
const MESSAGE_INTEGRITY: u16 = 0x0008;
const FINGERPRINT: u16 = 0x8028;
const HEADER: usize = 20;

/// What both sides are really called.
#[derive(Clone)]
pub(in crate::network) struct LongNames(Arc<(IceCreds, IceCreds)>);

impl LongNames {
    /// What the library has to be told about both sides, and how to translate it if that is not what
    /// they are called.
    pub fn shorten(local: IceCreds, remote: IceCreds) -> (IceCreds, IceCreds, Option<Self>) {
        if local.ufrag.len() + 1 + remote.ufrag.len() <= LIMIT {
            return (local, remote, None);
        }
        let short = |name: &str, side: &IceCreds| IceCreds { ufrag: name.to_owned(), pass: side.pass.clone() };
        let (here, there) = (short(HERE, &local), short(THERE, &remote));
        (here, there, Some(Self(Arc::new((local, remote)))))
    }

    /// A check of the other side as the library expects it. `None` if this is none it could take.
    pub fn arriving(&self, message: &[u8]) -> Option<Vec<u8>> {
        let (local, remote) = &*self.0;
        if !is_check(message) {
            return Some(message.to_vec());
        }
        let check = StunMessage::parse(message).ok()?;
        let genuine = check.split_username() == Some((&local.ufrag, &remote.ufrag))
            && check.verify(local.pass.as_bytes(), hmac_sha1);
        genuine.then(|| renamed(message, &format!("{HERE}:{THERE}"), &local.pass))?
    }

    /// A check of this side as the other one expects it.
    pub fn leaving(&self, message: &[u8]) -> Option<Vec<u8>> {
        let (local, remote) = &*self.0;
        if !is_check(message) {
            return None;
        }
        renamed(message, &format!("{}:{}", remote.ufrag, local.ufrag), &remote.pass)
    }
}

/// Whether this is a STUN binding request, the only message with a name in it.
fn is_check(message: &[u8]) -> bool {
    message.starts_with(&[0, 1])
}

/// The same message with another user name, signed again.
fn renamed(message: &[u8], username: &str, password: &str) -> Option<Vec<u8>> {
    let mut written = message.get(..HEADER)?.to_vec();
    let mut attributes = &message[HEADER..];
    while let [k0, k1, l0, l1, rest @ ..] = attributes {
        let length = usize::from(u16::from_be_bytes([*l0, *l1]));
        match u16::from_be_bytes([*k0, *k1]) {
            USERNAME => attribute(&mut written, USERNAME, username.as_bytes()),
            // Whatever follows is not signed
            MESSAGE_INTEGRITY | FINGERPRINT => break,
            kind => attribute(&mut written, kind, rest.get(..length)?),
        }
        attributes = rest.get(length.next_multiple_of(4)..).unwrap_or_default();
    }
    // Both cover a length that already counts themselves
    let count = |written: &mut Vec<u8>, more: usize| {
        let length = (written.len() - HEADER + more) as u16;
        written[2..4].copy_from_slice(&length.to_be_bytes());
    };
    count(&mut written, 24);
    let integrity = hmac_sha1(password.as_bytes(), &[&written]);
    attribute(&mut written, MESSAGE_INTEGRITY, &integrity);
    count(&mut written, 8);
    let mut checksum = flate2::Crc::new();
    checksum.update(&written);
    attribute(&mut written, FINGERPRINT, &(checksum.sum() ^ 0x5354_554E).to_be_bytes());
    Some(written)
}

fn attribute(message: &mut Vec<u8>, kind: u16, value: &[u8]) {
    message.extend(kind.to_be_bytes());
    message.extend((value.len() as u16).to_be_bytes());
    message.extend(value);
    message.resize(message.len().next_multiple_of(4), 0);
}

pub(in crate::network) fn hmac_sha1(key: &[u8], parts: &[&[u8]]) -> [u8; 20] {
    let mut mac = Hmac::<Sha1>::new_from_slice(key).expect("HMAC takes keys of any length");
    for part in parts {
        mac.update(part);
    }
    mac.finalize().into_bytes().into()
}

/// A check from `username` as clients send it.
#[cfg(test)]
pub(in crate::network) fn check(username: &str, password: &str) -> Vec<u8> {
    let mut request = vec![0, 1, 0, 0, 0x21, 0x12, 0xA4, 0x42];
    request.extend(rand::random::<[u8; 12]>());
    attribute(&mut request, USERNAME, b"");
    attribute(&mut request, 0x0024, &[0x6E, 0, 0, 0xFF]); // Priority
    attribute(&mut request, 0x802A, &[1; 8]); // Controlling
    attribute(&mut request, 0x0025, &[]); // Use this pair
    renamed(&request, username, password).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn side(name: &str, length: usize) -> IceCreds {
        IceCreds { ufrag: name.repeat(length), pass: name.repeat(24) }
    }

    #[test]
    fn short_names_stay() {
        let (local, remote, translated) = LongNames::shorten(side("a", 100), side("b", 27));
        assert_eq!((local.ufrag.len(), remote.ufrag.len()), (100, 27));
        assert!(translated.is_none());
        assert!(LongNames::shorten(side("a", 100), side("b", 28)).2.is_some());
    }

    #[test]
    fn checks_carry_the_real_names_outside_only() {
        let (host, client) = (side("h", 256), side("c", 256));
        let (host_here, client_there, at_host) = LongNames::shorten(host.clone(), client.clone());
        let (client_here, host_there, at_client) = LongNames::shorten(client.clone(), host.clone());
        let (at_host, at_client) = (at_host.unwrap(), at_client.unwrap());
        for (from, to, from_side, own, theirs) in [
            (&at_client, &at_host, (&host_there, &client_here), &host, &client),
            (&at_host, &at_client, (&client_there, &host_here), &client, &host),
        ] {
            // As the library writes it, for the receiver and with the receiver's password
            let inside = check(&format!("{}:{}", from_side.0.ufrag, from_side.1.ufrag), &from_side.0.pass);
            let outside = from.leaving(&inside).unwrap();
            let read = StunMessage::parse(&outside).unwrap();
            assert_eq!(read.split_username(), Some((own.ufrag.as_str(), theirs.ufrag.as_str())));
            assert!(read.verify(own.pass.as_bytes(), hmac_sha1));

            let arrived = to.arriving(&outside).unwrap();
            let read = StunMessage::parse(&arrived).unwrap();
            assert_eq!(read.split_username(), Some((HERE, THERE)));
            assert!(read.verify(own.pass.as_bytes(), hmac_sha1));
            assert_eq!(read.prio(), StunMessage::parse(&inside).unwrap().prio());

            let mut forged = outside.clone();
            forged[12] ^= 1;
            assert_eq!(to.arriving(&forged), None);
            let stranger = check(&format!("{}:{}", own.ufrag, "x".repeat(256)), &own.pass);
            assert_eq!(to.arriving(&stranger), None);
        }
        let response = [1, 1, 0, 0];
        assert_eq!(at_host.leaving(&response), None, "nothing to translate");
        assert_eq!(at_host.arriving(&response).unwrap(), response);
    }
}
