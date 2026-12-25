//! Reading back what a session sent, for tests

use bedrock_protocol_rs::packet::VersionedPacket;
use bedrock_protocol_rs::types::VarIntRead;

use super::GeyserSession;

impl GeyserSession {
    /// The packets of one kind that were sent since the last call. Forgets all others.
    pub(crate) fn take_sent<P: VersionedPacket>(&self) -> Vec<P> {
        std::mem::take(&mut *self.sent_packets.lock())
            .into_iter()
            .filter_map(|mut bytes| {
                let id = bytes.read_unsigned_var_int().unwrap();
                (id == P::packet_id())
                    .then(|| P::deserialize(&mut bytes, self.protocol_version()).unwrap())
            })
            .collect()
    }
}
