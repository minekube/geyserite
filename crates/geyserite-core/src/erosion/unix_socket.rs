//! The Unix socket of an Erosion plugin on the same machine
//!
//! Every packet is prefixed with its length.
//!
//! Ported from: org/geysermc/geyser/erosion/UnixSocketClientListener.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/erosion/UnixSocketClientListener.java
//! Ported from: org/geysermc/erosion/netty/VarIntLengthManager.java
//! Ported from: org/geysermc/erosion/netty/ErosionPacketDecoder.java

use std::io;
use std::sync::{Arc, Weak};

use bedrock_protocol_rs::types::VarIntWrite;
use bytes::{Buf, BufMut, Bytes, BytesMut};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::unix::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::UnixStream;
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver};

use super::packet::GeyserboundPacket;
use super::ActiveHandler;
use crate::session::GeyserSession;

pub fn create_client(session: &Arc<GeyserSession>, path: &str) -> io::Result<Arc<ActiveHandler>> {
    // The socket is local, so this doesn't have to wait for a network
    let stream = std::os::unix::net::UnixStream::connect(path)?;
    stream.set_nonblocking(true)?;
    let (reader, writer) = UnixStream::from_std(stream)?.into_split();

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
    handler: &ActiveHandler,
    mut socket: OwnedReadHalf,
) -> io::Result<()> {
    let mut buf = BytesMut::new();
    while socket.read_buf(&mut buf).await? > 0 {
        while let Some(frame) = next_frame(&mut buf)? {
            let Some(session) = session.upgrade() else { return Ok(()) };
            match GeyserboundPacket::decode(frame) {
                Ok(packet) => handler.handle(&session, packet),
                Err(error) => tracing::error!("Could not read an Erosion packet: {error}"),
            }
        }
    }
    Ok(())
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
    }
}
