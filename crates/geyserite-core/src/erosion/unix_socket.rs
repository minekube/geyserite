//! The Unix socket of an Erosion plugin on the same machine
//!
//! Every packet is prefixed with its length.
//!
//! Ported from: org/geysermc/geyser/erosion/UnixSocketClientListener.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/erosion/UnixSocketClientListener.java
//! Like `VarIntLengthManager` and `ErosionPacketDecoder` of the library org.geysermc.erosion

use std::io;
use std::sync::{Arc, Weak};

use bedrock_protocol_rs::types::VarIntWrite;
use bytes::{Buf, BufMut, Bytes, BytesMut};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::unix::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::UnixStream;
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver};

use super::packet::{GeyserboundPacket, MAX_SIZE};
use super::ActiveHandler;
use crate::network::unhandled_packets::log_failure;
use crate::session::event_loop::AnswersFrom;
use crate::session::GeyserSession;

pub fn create_client(session: &Arc<GeyserSession>, path: &str) -> io::Result<Arc<ActiveHandler>> {
    // The socket is local, so this doesn't have to wait for a network
    let stream = std::os::unix::net::UnixStream::connect(path)?;
    stream.set_nonblocking(true)?;
    let (reader, writer) = UnixStream::from_std(stream)?.into_split();

    #[expect(clippy::disallowed_methods, reason = "the server is on the same machine, and Java has no limit either")]
    let (sender, packets) = unbounded_channel();
    let handler = Arc::new(ActiveHandler::over_unix_socket(sender));
    handler.initialize(session);

    let session = Arc::downgrade(session);
    let connection = handler.clone();
    tokio::spawn(async move {
        let result = tokio::select! {
            result = read(&session, &connection, reader) => result,
            result = write(packets, writer) => result,
        };
        if let Err(error) = result {
            tracing::error!("The Unix socket of Erosion failed: {error}");
        }
        // Nobody will answer any more
        connection.close();
    });
    Ok(handler)
}

/// Ends when the handler is closed
async fn write(mut packets: UnboundedReceiver<Bytes>, mut socket: OwnedWriteHalf) -> io::Result<()> {
    while let Some(packet) = packets.recv().await {
        let mut frame = BytesMut::new();
        frame.write_unsigned_var_int(packet.len() as u32);
        frame.put_slice(&packet);
        socket.write_all(&frame).await?;
    }
    Ok(())
}

async fn read(
    session: &Weak<GeyserSession>,
    handler: &Arc<ActiveHandler>,
    mut socket: OwnedReadHalf,
) -> io::Result<()> {
    let mut buf = BytesMut::new();
    while socket.read_buf(&mut buf).await? > 0 {
        while let Some(frame) = next_frame(&mut buf)? {
            let Some(session) = session.upgrade() else { return Ok(()) };
            // Another one can have taken its place already, but this socket still belongs to it
            if GeyserboundPacket::is_answer(&frame) {
                read_packet(&session, handler, frame);
            } else {
                let (handler, frame) = (handler.clone(), Bytes::copy_from_slice(&frame));
                session.execute_packet_in_event_loop(frame.len(), move |session| read_packet(session, &handler, frame));
            }
            session.wait_for_room_from(AnswersFrom::Socket).await;
        }
    }
    Ok(())
}

fn read_packet(session: &GeyserSession, handler: &ActiveHandler, data: Bytes) {
    match GeyserboundPacket::decode(data) {
        Ok(packet) => handler.handle(session, packet),
        Err(error) => log_failure(session, "of Erosion", error),
    }
}

/// Takes the next packet out of the buffer if it is complete
fn next_frame(buf: &mut BytesMut) -> io::Result<Option<Bytes>> {
    const MAX_LENGTH_SIZE: usize = 5;
    let Some(last) = buf.iter().take(MAX_LENGTH_SIZE).position(|byte| byte & 0x80 == 0) else {
        if buf.len() >= MAX_LENGTH_SIZE {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "Length is too long."));
        }
        return Ok(None);
    };
    let length = buf[..=last].iter().rev().fold(0, |length, byte| {
        length << 7 | usize::from(byte & 0x7F)
    });
    if length > MAX_SIZE {
        return Err(io::Error::new(io::ErrorKind::InvalidData, format!("A packet of {length} bytes is too long.")));
    }
    let start = last + 1;
    if buf.len() - start < length {
        return Ok(None);
    }
    buf.advance(start);
    Ok(Some(buf.split_to(length).freeze()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_are_taken_when_they_are_complete() {
        let mut buf = BytesMut::from(&[2, 7][..]);
        assert_eq!(next_frame(&mut buf).unwrap(), None);
        buf.put_slice(&[8, 1, 9, 0x80]);
        assert_eq!(next_frame(&mut buf).unwrap().unwrap(), [7, 8][..]);
        assert_eq!(next_frame(&mut buf).unwrap().unwrap(), [9][..]);
        assert_eq!(next_frame(&mut buf).unwrap(), None);
        buf.put_u8(1);
        buf.put_slice(&[5; 128]);
        assert_eq!(next_frame(&mut buf).unwrap().unwrap(), [5; 128][..]);
        assert!(buf.is_empty());
    }

    #[test]
    fn the_length_has_at_most_five_bytes() {
        let mut buf = BytesMut::from(&[0xFF; 5][..]);
        assert_eq!(next_frame(&mut buf).unwrap_err().to_string(), "Length is too long.");
        // Nobody has to wait for all of this before it is refused
        let mut buf = BytesMut::from(&[0xFF, 0xFF, 0xFF, 0x7F][..]);
        assert_eq!(next_frame(&mut buf).unwrap_err().to_string(), "A packet of 268435455 bytes is too long.");
    }
}
