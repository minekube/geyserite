use bedrockrs_macros::{gamepacket, ProtoCodec};

/// Filter text packet - used to filter text content
///
/// Sent from client to server to request text filtering.
/// Sent from server to client to indicate filtering result.
#[gamepacket(id = 163)]
#[derive(ProtoCodec, Clone, Debug)]
pub struct FilterTextPacket {
    /// The text to filter or the filtered result
    pub text: String,
    /// Whether this packet is from the server (response) or client (request)
    pub from_server: bool,
}
