//! Cookies that prove a client receives what is sent to its address, without keeping any state for it.
//!
//! Ported from: org/cloudburstmc/netty/util/SipHash.java
//! Ported from: org/cloudburstmc/netty/channel/raknet/config/RakServerCookieMode.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/transport-raknet/src/main/java/org/cloudburstmc/netty/util/SipHash.java

use std::net::{IpAddr, SocketAddr};

use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

const MINUTE: u64 = 60_000;
/// How long one key signs, in milliseconds.
const EPOCH: u64 = 10 * MINUTE;

/// What the server does with cookies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CookieMode {
    /// Sends and checks them.
    Active,
    /// Neither sends nor expects them.
    Invalid,
    /// Takes any, as something in front of the server deals with them.
    Off,
    /// Something in front of the server sends and checks them, only their age is checked again.
    Offloaded,
    /// Something in front of the server sends them, signed with the same secret.
    OffloadedPsk,
}

impl CookieMode {
    /// Whether whoever connects surely owns the address, so that it may replace an older connection.
    pub(super) fn proves_address(self) -> bool {
        !matches!(self, Self::Invalid | Self::Off)
    }
}

/// Makes and checks cookies of one secret. Times are in milliseconds since the Unix epoch.
#[derive(Debug, Clone)]
pub struct Cookies {
    secret: [u8; 32],
}

impl Cookies {
    pub fn new(secret: [u8; 32]) -> Self {
        Self { secret }
    }

    /// 24 bits signature, 4 bits minute, 4 bits RakNet version.
    pub fn generate(&self, sender: SocketAddr, protocol_version: u8, now: u64) -> u32 {
        let minute = (now / MINUTE) as u8 & 0x0f;
        let stamp = minute << 4 | protocol_version.wrapping_sub(1) & 0x0f;
        self.signature(sender, stamp, now) << 8 | u32::from(stamp)
    }

    pub fn is_valid(&self, cookie: u32, sender: SocketAddr, mode: CookieMode, now: u64) -> bool {
        if mode == CookieMode::Off {
            return true;
        }
        let stamp = cookie as u8;
        let age = ((now / MINUTE) as u8).wrapping_sub(stamp >> 4) & 0x0f;
        if age > 1 {
            return false;
        }
        // Signed with the key of when it was made, which may have changed since
        mode == CookieMode::Offloaded
            || cookie >> 8 == self.signature(sender, stamp, now.saturating_sub(u64::from(age) * MINUTE))
    }

    fn signature(&self, sender: SocketAddr, stamp: u8, time: u64) -> u32 {
        let mut data = match sender.ip() {
            IpAddr::V4(ip) => ip.octets().to_vec(),
            IpAddr::V6(ip) => ip.octets().to_vec(),
        };
        data.extend(sender.port().to_be_bytes());
        data.push(stamp);

        let mut mac = Hmac::<Sha256>::new_from_slice(&self.secret).expect("HMAC takes keys of any length");
        mac.update(&(time / EPOCH).to_be_bytes());
        let key = mac.finalize().into_bytes();
        let half = |start: usize| u64::from_le_bytes(key[start..start + 8].try_into().expect("8 bytes"));
        sip_hash(&data, half(0), half(8)) as u32 & 0xff_ffff
    }
}

/// SipHash-2-4.
fn sip_hash(data: &[u8], k0: u64, k1: u64) -> u64 {
    fn rounds(v: &mut [u64; 4], count: usize) {
        for _ in 0..count {
            v[0] = v[0].wrapping_add(v[1]);
            v[1] = v[1].rotate_left(13) ^ v[0];
            v[0] = v[0].rotate_left(32);
            v[2] = v[2].wrapping_add(v[3]);
            v[3] = v[3].rotate_left(16) ^ v[2];
            v[0] = v[0].wrapping_add(v[3]);
            v[3] = v[3].rotate_left(21) ^ v[0];
            v[2] = v[2].wrapping_add(v[1]);
            v[1] = v[1].rotate_left(17) ^ v[2];
            v[2] = v[2].rotate_left(32);
        }
    }

    let mut v = [
        0x736f6d6570736575 ^ k0,
        0x646f72616e646f6d ^ k1,
        0x6c7967656e657261 ^ k0,
        0x7465646279746573 ^ k1,
    ];
    let mut absorb = |word: u64| {
        v[3] ^= word;
        rounds(&mut v, 2);
        v[0] ^= word;
    };
    let mut chunks = data.chunks_exact(8);
    for chunk in &mut chunks {
        absorb(u64::from_le_bytes(chunk.try_into().expect("8 bytes")));
    }
    let mut last = [0; 8];
    last[..chunks.remainder().len()].copy_from_slice(chunks.remainder());
    last[7] = data.len() as u8;
    absorb(u64::from_le_bytes(last));
    v[2] ^= 0xff;
    rounds(&mut v, 4);
    v[0] ^ v[1] ^ v[2] ^ v[3]
}

#[cfg(test)]
mod tests {
    use super::*;

    const SENDER: SocketAddr = SocketAddr::new(IpAddr::V4(std::net::Ipv4Addr::LOCALHOST), 12345);

    fn cookies() -> Cookies {
        Cookies::new(std::array::from_fn(|index| index as u8 + 1))
    }

    #[test]
    fn hashes_like_the_reference_implementation() {
        // The first vectors of the SipHash-2-4 authors, for the key 00 01 .. 0f
        let (k0, k1) = (0x0706050403020100, 0x0f0e0d0c0b0a0908);
        let data: Vec<u8> = (0..15).collect();
        assert_eq!(sip_hash(&[], k0, k1), 0x726fdb47dd0e0e31);
        assert_eq!(sip_hash(&data[..8], k0, k1), 0x93f5f5799a932462);
        assert_eq!(sip_hash(&data, k0, k1), 0xa129ca6149be45e5);
    }

    #[test]
    fn keys_rotate_with_the_epoch() {
        let (first, second) = (cookies().generate(SENDER, 11, 0), cookies().generate(SENDER, 11, EPOCH));
        assert_ne!(first >> 8, second >> 8);
        assert_eq!(first & 0x0f, 10);
    }

    #[test]
    fn stays_valid_over_the_change_of_keys() {
        let cookie = cookies().generate(SENDER, 11, EPOCH - 10_000);
        assert!(cookies().is_valid(cookie, SENDER, CookieMode::Active, EPOCH + 10_000));
    }

    #[test]
    fn expires() {
        let cookie = cookies().generate(SENDER, 11, 5 * MINUTE);
        assert!(cookies().is_valid(cookie, SENDER, CookieMode::Active, 7 * MINUTE - 1));
        for mode in [CookieMode::Active, CookieMode::Offloaded, CookieMode::OffloadedPsk] {
            assert!(!cookies().is_valid(cookie, SENDER, mode, 7 * MINUTE + 1000), "{mode:?}");
        }
        assert!(cookies().is_valid(cookie, SENDER, CookieMode::Off, 7 * MINUTE + 1000));
    }

    #[test]
    fn belongs_to_one_address_and_secret() {
        let cookie = cookies().generate(SENDER, 11, 0);
        let mut other = SENDER;
        other.set_port(12346);
        assert!(!cookies().is_valid(cookie, other, CookieMode::Active, 0));
        assert!(cookies().is_valid(cookie, other, CookieMode::Offloaded, 0));
        assert!(!Cookies::new([7; 32]).is_valid(cookie, SENDER, CookieMode::OffloadedPsk, 0));
    }
}
