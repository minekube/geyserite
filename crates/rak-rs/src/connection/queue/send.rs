use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;

#[cfg(feature = "async_std")]
use async_std::net::UdpSocket;
#[cfg(feature = "async_std")]
use async_std::task::sleep as pace_sleep;

use binary_util::interfaces::Writer;
#[cfg(feature = "async_tokio")]
use tokio::net::UdpSocket;
#[cfg(feature = "async_tokio")]
use tokio::time::sleep as pace_sleep;

use crate::protocol::ack::{Ack, Ackable, Record, SingleRecord};
use crate::protocol::frame::{Frame, FramePacket};
use crate::protocol::packet::RakPacket;
use crate::protocol::reliability::Reliability;
use crate::protocol::RAKNET_HEADER_FRAME_OVERHEAD;
use crate::util::{to_address_token, SafeGenerator};
use crate::{rakrs_debug, rakrs_debug_buffers};

use super::{FragmentQueue, FragmentQueueError, NetQueue, RecoveryQueue};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SendQueueError {
    /// The packet is too large to be sent.
    PacketTooLarge,
    /// Parsing Error
    ParseError,
    /// Fragmentation error
    FragmentError(FragmentQueueError),
    /// Send queue error
    SendError,
}

impl std::fmt::Display for SendQueueError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}",
            match self {
                SendQueueError::PacketTooLarge => "Packet too large".to_string(),
                SendQueueError::ParseError => "Parse error".to_string(),
                SendQueueError::FragmentError(e) => format!("Fragment error: {}", e),
                SendQueueError::SendError => "Send error".to_string(),
            }
        )
    }
}

impl std::error::Error for SendQueueError {}

/// This queue is used to prioritize packets being sent out
/// Packets that are old, are either dropped or requested again.
/// You can define this behavior with the `timeout` property.
#[derive(Debug, Clone)]
pub struct SendQueue {
    mtu_size: u16,

    /// The amount of time that needs to pass for a packet to be
    /// dropped or requested again.
    _timeout: u16,

    /// The amount of times we should retry sending a packet before
    /// dropping it from the queue. This is currently set to `5`.
    _max_tries: u16,

    /// The current sequence number. This is incremented every time
    /// a packet is sent reliably. We can resend these if they are
    /// NAcked.
    send_seq: SafeGenerator<u32>,

    /// The current reliable index number.
    /// a packet is sent reliably an sequenced.
    reliable_seq: SafeGenerator<u32>,

    /// The current recovery queue.
    ack: RecoveryQueue<FramePacket>,

    /// The fragment queue.
    fragment_queue: FragmentQueue,

    /// The ordered channels.
    /// (send_seq, reliable_seq)
    order_channels: HashMap<u8, (u32, u32)>,

    ready: Vec<Frame>,

    socket: Arc<UdpSocket>,

    address: SocketAddr,
}

impl SendQueue {
    pub fn new(
        mtu_size: u16,
        _timeout: u16,
        _max_tries: u16,
        socket: Arc<UdpSocket>,
        address: SocketAddr,
    ) -> Self {
        Self {
            mtu_size,
            _timeout,
            _max_tries,
            send_seq: SafeGenerator::new(),
            reliable_seq: SafeGenerator::new(),
            ack: RecoveryQueue::new(),
            fragment_queue: FragmentQueue::new(),
            order_channels: HashMap::new(),
            ready: Vec::new(),
            socket,
            address,
        }
    }

    /// Updates the MTU used to size outgoing fragments.
    ///
    /// A RakNet client may send several `SessionInfoRequest` retries during MTU
    /// discovery, each declaring a different `mtu_size` as it narrows in on the
    /// value its own receive buffer actually supports. The server must honor the
    /// client's most recently declared MTU for all subsequent sends, or fragments
    /// sized for a stale, larger MTU get silently truncated by the client's UDP
    /// receive buffer, corrupting split-packet reassembly.
    pub(crate) fn set_mtu_size(&mut self, mtu_size: u16) {
        self.mtu_size = mtu_size;
    }

    /// Create a new SendQueue with specific initial sequence numbers.
    /// Used to continue from handshake sequence numbers.
    pub fn with_sequences(
        mtu_size: u16,
        _timeout: u16,
        _max_tries: u16,
        socket: Arc<UdpSocket>,
        address: SocketAddr,
        initial_send_seq: u32,
        initial_reliable_seq: u32,
    ) -> Self {
        Self {
            mtu_size,
            _timeout,
            _max_tries,
            send_seq: SafeGenerator::with_value(initial_send_seq),
            reliable_seq: SafeGenerator::with_value(initial_reliable_seq),
            ack: RecoveryQueue::new(),
            fragment_queue: FragmentQueue::new(),
            order_channels: HashMap::new(),
            ready: Vec::new(),
            socket,
            address,
        }
    }

    /// Send a packet based on its reliability.
    /// Note, reliability will be set to `Reliability::ReliableOrd` if
    /// the buffer is larger than max MTU.
    pub async fn insert(
        &mut self,
        packet: &[u8],
        reliability: Reliability,
        immediate: bool,
        channel: Option<u8>,
    ) -> Result<(), SendQueueError> {
        rakrs_debug!(
            true,
            "Inserting packet into send queue: {} bytes",
            packet.len()
        );
        rakrs_debug!("Write is now processing packet");
        let reliable = if packet.len() > (self.mtu_size - RAKNET_HEADER_FRAME_OVERHEAD) as usize {
            Reliability::ReliableOrd
        } else {
            reliability
        };

        rakrs_debug!("Write is now processing packet: {:?}", reliable);

        match reliability {
            Reliability::Unreliable => {
                // we can just send this packet out immediately.
                let frame = Frame::new(Reliability::Unreliable, Some(packet));
                self.send_frame(frame).await;
                return Ok(());
            }
            Reliability::Reliable => {
                // we need to send this packet out reliably.
                let frame = Frame::new(Reliability::Reliable, Some(packet));
                self.send_frame(frame).await;
                return Ok(());
            }
            _ => {}
        };

        // do another integrity check
        // this is to check to see if we really need to split this packet.
        if packet.len() > (self.mtu_size - RAKNET_HEADER_FRAME_OVERHEAD) as usize {
            // we need to split this packet!
            // pass the buffer to the fragment queue.

            rakrs_debug!("Write is now splitting, too large: {:?}", reliability);

            let fragmented = self.fragment_queue.split_insert(&packet, self.mtu_size);

            if fragmented.is_ok() {
                let frag_id = fragmented.unwrap();
                let (_, frames) = self.fragment_queue.get_mut(&frag_id).unwrap();
                let (ord_seq, ord_index) = self
                    .order_channels
                    .entry(channel.unwrap_or(0))
                    .or_insert((0, 0));

                for frame in frames.iter_mut() {
                    frame.reliability = reliability;
                    frame.sequence_index = Some(*ord_seq);
                    frame.order_channel = Some(channel.unwrap_or(0));
                    frame.order_index = Some(*ord_index);

                    if frame.reliability.is_reliable() {
                        frame.reliable_index = Some(self.reliable_seq.next());
                    }
                }

                *ord_index = ord_index.wrapping_add(1);
                *ord_seq = ord_seq.wrapping_add(1);

                // Send each fragment frame as a separate FramePacket
                // Each frame fits within MTU, so we send them individually
                let frames_to_send: Vec<Frame> = frames.clone();

                rakrs_debug!(
                    "Sending {} fragment frames for fragment id {}",
                    frames_to_send.len(),
                    frag_id
                );

                // Unlike unfragmented frames (which respect `immediate` and can be paced
                // across ticks via `self.ready` + `update()`), every fragment of a split
                // packet is always sent right here, synchronously, regardless of
                // `immediate`. A single large Bedrock packet (e.g. StartGame with an
                // embedded block palette, tens to well over a hundred KB) splits into
                // dozens to hundreds of MTU-sized fragments, all written to the UDP
                // socket back-to-back with no yield point in between. UDP has no flow
                // control: bursting that many datagrams faster than the OS/receiver can
                // drain its receive buffer risks silent packet loss, which stalls the
                // client's split-packet reassembly for that packet. Yielding briefly
                // every FRAGMENT_PACE_WINDOW frames gives the runtime and network stack
                // room to actually flush the socket between chunks of the burst, at a
                // negligible added-latency cost for the (rare) packets large enough to
                // fragment at all.
                const FRAGMENT_PACE_WINDOW: usize = 16;

                for (fi, frame) in frames_to_send.iter().enumerate() {
                    if fi > 0 && fi % FRAGMENT_PACE_WINDOW == 0 {
                        pace_sleep(std::time::Duration::from_millis(1)).await;
                    }

                    let mut pk = FramePacket::new();
                    pk.sequence = self.send_seq.next();
                    pk.reliability = reliability;
                    pk.frames.push(frame.clone());

                    if let Ok(p) = pk.write_to_bytes() {
                        self.send_stream(p.as_slice()).await;

                        // Track for ACK/retransmission if reliable
                        if pk.reliability.is_reliable() {
                            self.ack.insert_id(pk.sequence, pk);
                        }
                    } else {
                        return Err(SendQueueError::SendError);
                    }
                }

                // Clean up the fragment queue entry since we've sent all frames
                self.fragment_queue.remove(&frag_id);

                return Ok(());
            } else {
                // we couldn't send this frame!
                return Err(SendQueueError::FragmentError(fragmented.unwrap_err()));
            }
        } else {
            // we're not gonna send this frame out yet!
            // we need to wait for the next tick.
            let mut frame = Frame::new(reliable, Some(packet));

            if frame.reliability.is_reliable() {
                frame.reliable_index = Some(self.reliable_seq.next());
            }

            if frame.reliability.is_ordered() {
                let (_, ord_index) = self
                    .order_channels
                    .entry(channel.unwrap_or(0))
                    .or_insert((0, 0));
                frame.order_index = Some(*ord_index);
                frame.sequence_index = Some(self.send_seq.get());
                *ord_index = ord_index.wrapping_add(1);
            } else if frame.reliability.is_sequenced() {
                let (seq_index, ord_index) = self
                    .order_channels
                    .entry(channel.unwrap_or(0))
                    .or_insert((0, 0));
                *seq_index = seq_index.wrapping_add(1);
                frame.order_index = Some(*ord_index);
                frame.sequence_index = Some(*seq_index);
            }

            if immediate {
                self.send_frame(frame).await;
            } else {
                self.ready.push(frame);
            }

            return Ok(());
        }
    }

    /// A wrapper to send a single frame over the wire.
    /// While also reliabily tracking it.
    async fn send_frame(&mut self, mut frame: Frame) {
        let mut pk = FramePacket::new();
        pk.sequence = self.send_seq.next();
        pk.reliability = frame.reliability;

        // Set reliable_index if not already assigned (e.g. from insert() for ReliableOrd).
        // Avoids double-incrementing the reliable sequence counter.
        if pk.reliability.is_reliable() && frame.reliable_index.is_none() {
            frame.reliable_index = Some(self.reliable_seq.next());
        }

        pk.frames.push(frame);

        if pk.reliability.is_reliable() {
            self.ack.insert_id(pk.sequence, pk.clone());
        }

        if let Ok(buf) = pk.write_to_bytes() {
            rakrs_debug!("[!] Write sent the packet.. {:?}", buf.as_slice());
            self.send_stream(buf.as_slice()).await;
        } else {
            rakrs_debug_buffers!(true, "SendQ: Failed to send frame: {:?}", pk);
        }
    }

    pub(crate) async fn send_stream(&mut self, packet: &[u8]) {
        rakrs_debug_buffers!(false, "SendQ: {}\n{:?}\n", packet.len(), packet);

        // Check if socket is connected (has a peer address)
        // Connected sockets must use send(), unconnected sockets use send_to()
        // On macOS/BSD, using send_to() on a connected socket fails with error 56
        let result = if self.socket.peer_addr().is_ok() {
            self.socket.send(packet).await
        } else {
            self.socket.send_to(packet, &self.address).await
        };

        if let Err(e) = result {
            // we couldn't sent the packet!
            rakrs_debug!(
                true,
                "[{}] Failed to send packet! {:?}",
                to_address_token(self.address),
                e
            );
        }
    }

    pub async fn send_packet(
        &mut self,
        packet: RakPacket,
        reliability: Reliability,
        immediate: bool,
    ) -> Result<(), SendQueueError> {
        // parse the packet
        if let Ok(buf) = packet.write_to_bytes() {
            if let Err(e) = self
                .insert(buf.as_slice(), reliability, immediate, None)
                .await
            {
                rakrs_debug!(
                    true,
                    "[{}] Failed to insert packet into send queue: {:?}",
                    to_address_token(self.address),
                    e
                );
                return Err(e);
            }
            return Ok(());
        } else {
            return Err(SendQueueError::ParseError);
        }
    }

    /// Get the current send sequence number
    pub fn get_send_seq(&self) -> u32 {
        self.send_seq.get()
    }

    /// Get the current reliable sequence number
    pub fn get_reliable_seq(&self) -> u32 {
        self.reliable_seq.get()
    }

    pub async fn update(&mut self) {
        // Send each ready frame as its own FramePacket. This is correct (every frame
        // gets its own sequence number and independent ACK/retransmit tracking) but
        // not maximally efficient - real RakNet implementations pack multiple small
        // frames into a single FramePacket up to MTU size to cut per-packet overhead.
        // Deferred: doing that here would mean a shared sequence number and combined
        // ACK/retransmit tracking across frames of possibly-different reliability
        // within one packet, which touches every connection's send path - not worth
        // the correctness risk without dedicated load testing beyond what this repo's
        // join-proof regression check exercises.
        for frame in self.ready.drain(..).collect::<Vec<Frame>>() {
            self.send_frame(frame).await;
        }

        // Retransmit packets that haven't been ACKed within the timeout
        // Only retransmit packets older than 500ms to give ACKs time to arrive
        // This prevents excessive retransmissions when ACKs are in flight
        const RETRANSMIT_TIMEOUT_MS: u64 = 500;
        let resend_queue = self.ack.flush_old(RETRANSMIT_TIMEOUT_MS);

        for packet in resend_queue.iter() {
            if let Ok(buf) = packet.write_to_bytes() {
                self.send_stream(buf.as_slice()).await;
            }
        }
    }
}

impl Ackable for SendQueue {
    type NackItem = FramePacket;

    fn ack(&mut self, ack: Ack) {
        if ack.is_nack() {
            return;
        }

        // these packets are acknowledged, so we can remove them from the queue.
        for record in ack.records.iter() {
            match record {
                Record::Single(SingleRecord { sequence }) => {
                    if let Ok(_) = self.ack.remove(sequence.0) {};
                }
                Record::Range(ranged) => {
                    for i in ranged.start.0..ranged.end.0 {
                        if let Ok(_) = self.ack.remove(i) {};
                    }
                }
            }
        }
    }

    fn nack(&mut self, nack: Ack) -> Vec<FramePacket> {
        if !nack.is_nack() {
            return Vec::new();
        }

        let mut resend_queue = Vec::<FramePacket>::new();

        // we need to get the packets to resend.
        for record in nack.records.iter() {
            match record {
                Record::Single(single) => {
                    if let Ok(packet) = self.ack.get(single.sequence.0) {
                        resend_queue.push(packet.clone());
                    }
                }
                Record::Range(ranged) => {
                    for i in ranged.start.0..ranged.end.0 {
                        if let Ok(packet) = self.ack.get(i) {
                            resend_queue.push(packet.clone());
                        }
                    }
                }
            }
        }

        return resend_queue;
    }
}
