//! UDP sockets that behave like everywhere else.
//!
//! No Java counterpart: the sockets of the JVM already do.

use std::io;
use std::os::windows::io::{AsRawSocket, AsSocket};
use std::ptr::null_mut;

use windows_sys::Win32::Networking::WinSock::{WSAIoctl, SIO_UDP_CONNRESET, SIO_UDP_NETRESET, SOCKET, WSAEMSGSIZE};

/// Doesn't tell about datagrams that found nobody. Otherwise the next `recv_from` fails after each of them, and
/// anybody who leaves while something is still sent to them would hold up everybody else. With Java there are no such
/// errors either.
pub fn ignore_unreachable(socket: &impl AsSocket) -> io::Result<()> {
    for what in [SIO_UDP_CONNRESET, SIO_UDP_NETRESET] {
        let (tells, mut length) = (0_i32, 0);
        // SAFETY: the socket is open, and the function reads a number of the size that is told
        let result = unsafe {
            WSAIoctl(
                socket.as_socket().as_raw_socket() as SOCKET,
                what,
                (&raw const tells).cast(),
                size_of_val(&tells) as u32,
                null_mut(),
                0,
                &mut length,
                null_mut(),
                None,
            )
        };
        if result != 0 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}

/// Whether `recv_from` failed because the datagram didn't fit. Others cut it off and say nothing.
pub fn is_cut_off(error: &io::Error) -> bool {
    error.raw_os_error() == Some(WSAEMSGSIZE)
}

#[cfg(test)]
mod tests {
    use std::net::UdpSocket;

    use super::*;

    #[test]
    fn somebody_who_left_is_no_error() {
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        ignore_unreachable(&socket).unwrap();
        let gone = UdpSocket::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        for _ in 0..10 {
            socket.send_to(b"hello", gone).unwrap();
        }
        let sender = UdpSocket::bind("127.0.0.1:0").unwrap();
        sender.send_to(b"0123456789", socket.local_addr().unwrap()).unwrap();
        sender.send_to(b"ok", socket.local_addr().unwrap()).unwrap();
        let mut buffer = [0; 4];
        assert!(is_cut_off(&socket.recv_from(&mut buffer).unwrap_err()));
        assert_eq!(socket.recv_from(&mut buffer).unwrap().0, 2);
    }
}
