//! Tells containers whether the Geyserite that runs already takes players.
//!
//! No Java counterpart: Geyser has no such command. The one that runs keeps a file with what there is
//! to ask. So whoever asks needs neither the config, which the command line can change, nor the memory
//! of a second Geyserite.

use std::fs;
use std::io::{ErrorKind, Read, Write};
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{bail, ensure, Context};

const PATIENCE: Duration = Duration::from_secs(4);

/// How to see from this machine that players can join.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Probe {
    /// Signaling answers a ping as it would answer the game.
    Http(SocketAddr),
    /// Signaling with a certificate tells everybody without TLS to use it.
    Https(SocketAddr),
    /// Nobody here can ask external signaling, so it is enough that the port of the players is in use.
    Udp(SocketAddr),
}

fn file(folder: &Path) -> PathBuf {
    folder.join("cache").join("health")
}

/// Keeps `probe` for [`check`], or that nobody can join.
pub(crate) fn announce(folder: &Path, probe: Option<Probe>) {
    let file = file(folder);
    let (kind, address) = match probe {
        Some(Probe::Http(address)) => ("http", address),
        Some(Probe::Https(address)) => ("https", address),
        Some(Probe::Udp(address)) => ("udp", address),
        None => {
            // It is only there after a start
            let _ = fs::remove_file(file);
            return;
        }
    };
    let written = fs::create_dir_all(folder.join("cache")).and_then(|()| fs::write(&file, format!("{kind} {address}\n")));
    if let Err(error) = written {
        tracing::warn!("The health check will fail, as {} could not be written: {error}", file.display());
    }
}

/// Fails unless the Geyserite that has its data in `folder` takes players.
pub fn check(folder: &Path) -> anyhow::Result<()> {
    let probe = fs::read_to_string(file(folder)).context("No Geyserite that takes players has its data here")?;
    let (kind, address) = probe.trim_end().split_once(' ').context("The file for the health check is broken")?;
    let address: SocketAddr = address.parse()?;
    match kind {
        "http" => check_signaling(address, 200),
        "https" => check_signaling(address, 426),
        _ => check_in_use(address),
    }
}

fn check_signaling(mut address: SocketAddr, healthy: u16) -> anyhow::Result<()> {
    if address.ip().is_unspecified() {
        address.set_ip(if address.is_ipv4() { Ipv4Addr::LOCALHOST.into() } else { Ipv6Addr::LOCALHOST.into() });
    }
    let status = ask(address).with_context(|| format!("Geyserite takes no players, nothing answers on {address}"))?;
    ensure!(status == healthy.to_string(), "Geyserite takes no players, signaling answers with status {status:?}");
    Ok(())
}

/// The status of the answer to a ping.
fn ask(address: SocketAddr) -> std::io::Result<String> {
    let mut stream = TcpStream::connect_timeout(&address, PATIENCE)?;
    stream.set_read_timeout(Some(PATIENCE))?;
    stream.set_write_timeout(Some(PATIENCE))?;
    stream.write_all(format!("GET /v1/join HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n").as_bytes())?;
    let mut start = [0; b"HTTP/1.1 200".len()];
    stream.read_exact(&mut start)?;
    Ok(String::from_utf8_lossy(&start[b"HTTP/1.1 ".len()..]).into_owned())
}

fn check_in_use(address: SocketAddr) -> anyhow::Result<()> {
    match UdpSocket::bind(address) {
        Err(error) if error.kind() == ErrorKind::AddrInUse => Ok(()),
        Err(error) => Err(error).with_context(|| format!("Nobody can listen on {address}")),
        Ok(_) => bail!("Geyserite takes no players, UDP port {} is not in use", address.port()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn external_signaling_needs_the_port_of_nethernet() {
        let folder = tempfile::tempdir().unwrap();
        let taken = UdpSocket::bind("127.0.0.1:0").unwrap();
        announce(folder.path(), Some(Probe::Udp(taken.local_addr().unwrap())));
        check(folder.path()).unwrap();
        drop(taken);
        assert!(check(folder.path()).is_err());
    }

    #[test]
    fn only_the_right_status_is_healthy() {
        let folder = tempfile::tempdir().unwrap();
        for (answer, http, https) in [
            ("HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}", true, false),
            ("HTTP/1.1 426 Upgrade Required\r\nContent-Length: 0\r\n\r\n", false, true),
            ("HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\n\r\n", false, false),
            ("", false, false),
        ] {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let address = SocketAddr::from(([0, 0, 0, 0], listener.local_addr().unwrap().port()));
            for (probe, healthy) in [(Probe::Http(address), http), (Probe::Https(address), https)] {
                announce(folder.path(), Some(probe));
                std::thread::scope(|scope| {
                    scope.spawn(|| {
                        let (mut stream, _) = listener.accept().unwrap();
                        let mut request = [0; 1024];
                        let length = stream.read(&mut request).unwrap();
                        assert!(request[..length].starts_with(b"GET /v1/join HTTP/1.1\r\n"));
                        stream.write_all(answer.as_bytes()).unwrap();
                    });
                    let checked = check(folder.path());
                    assert_eq!(checked.is_ok(), healthy, "{answer:?} for {probe:?}: {checked:?}");
                });
            }
        }
    }

    #[test]
    fn nobody_runs_without_the_file() {
        let folder = tempfile::tempdir().unwrap();
        assert!(check(folder.path()).is_err());
        let taken = UdpSocket::bind("127.0.0.1:0").unwrap();
        announce(folder.path(), Some(Probe::Udp(taken.local_addr().unwrap())));
        check(folder.path()).unwrap();
        // After a stop, when somebody else can have the port
        announce(folder.path(), None);
        assert!(check(folder.path()).is_err());
    }
}
