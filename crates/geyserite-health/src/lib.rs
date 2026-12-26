//! Tells containers whether the Geyserite that runs already takes players.
//!
//! No Java counterpart: Geyser has no such command. The one that runs keeps a file with what there is
//! to ask. So whoever asks needs neither the config, which the command line can change, nor the memory
//! of a second Geyserite.

use std::fmt;
use std::fs::{self, File};
use std::io::{self, ErrorKind, Read, Write};
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

const PATIENCE: Duration = Duration::from_secs(4);

/// How to see from this machine that players can join.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Probe {
    /// Signaling answers a ping as it would answer the game.
    Http(SocketAddr),
    /// Signaling with a certificate tells everybody without TLS to use it.
    Https(SocketAddr),
    /// Nobody here can ask external signaling, so it is enough that the port of the players is in use.
    Udp(SocketAddr),
}

impl Probe {
    fn parse(text: &str) -> Option<Self> {
        let (kind, address) = text.trim_end().split_once(' ')?;
        let kind = match kind {
            "http" => Self::Http,
            "https" => Self::Https,
            "udp" => Self::Udp,
            _ => return None,
        };
        address.parse().ok().map(kind)
    }
}

impl fmt::Display for Probe {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Http(address) => write!(f, "http {address}"),
            Self::Https(address) => write!(f, "https {address}"),
            Self::Udp(address) => write!(f, "udp {address}"),
        }
    }
}

/// Where the Geyserite that has its data in `folder` keeps what there is to ask.
pub fn file(folder: &Path) -> PathBuf {
    folder.join("cache").join("health")
}

/// Keeps `probe` for [`check`], or that nobody can join.
pub fn announce(folder: &Path, probe: Option<Probe>) -> io::Result<()> {
    let file = file(folder);
    let Some(probe) = probe else {
        // It is only there after a start
        let _ = fs::remove_file(file);
        return Ok(());
    };
    fs::create_dir_all(folder.join("cache"))?;
    fs::write(file, format!("{probe}\n"))
}

/// The whole program: [`check`] with an exit code and the reason on stderr.
#[expect(clippy::print_stderr, reason = "Docker shows it")]
pub fn run(folder: &Path) -> ExitCode {
    match check(folder) {
        Ok(()) => ExitCode::SUCCESS,
        Err(reason) => {
            eprintln!("{reason}");
            ExitCode::FAILURE
        }
    }
}

/// Fails unless the Geyserite that has its data in `folder` takes players.
pub fn check(folder: &Path) -> Result<(), String> {
    // More than the longest address needs
    let mut buffer = [0; 128];
    let length = File::open(file(folder))
        .and_then(|mut file| file.read(&mut buffer))
        .map_err(|error| format!("No Geyserite that takes players has its data here: {error}"))?;
    let probe = std::str::from_utf8(&buffer[..length]).ok().and_then(Probe::parse);
    match probe.ok_or("The file for the health check is broken")? {
        Probe::Http(address) => check_signaling(address, b"200"),
        Probe::Https(address) => check_signaling(address, b"426"),
        Probe::Udp(address) => check_in_use(address),
    }
}

fn check_signaling(mut address: SocketAddr, healthy: &[u8; 3]) -> Result<(), String> {
    if address.ip().is_unspecified() {
        address.set_ip(if address.is_ipv4() { Ipv4Addr::LOCALHOST.into() } else { Ipv6Addr::LOCALHOST.into() });
    }
    let status = ask(address)
        .map_err(|error| format!("Geyserite takes no players, nothing answers on {address}: {error}"))?;
    if status != *healthy {
        let status = String::from_utf8_lossy(&status);
        return Err(format!("Geyserite takes no players, signaling answers with status {status:?}"));
    }
    Ok(())
}

/// The status of the answer to a ping.
fn ask(address: SocketAddr) -> io::Result<[u8; 3]> {
    let mut stream = TcpStream::connect_timeout(&address, PATIENCE)?;
    stream.set_read_timeout(Some(PATIENCE))?;
    stream.set_write_timeout(Some(PATIENCE))?;
    stream.write_all(format!("GET /v1/join HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n").as_bytes())?;
    let (mut version, mut status) = ([0; b"HTTP/1.1 ".len()], [0; 3]);
    stream.read_exact(&mut version)?;
    stream.read_exact(&mut status)?;
    Ok(status)
}

fn check_in_use(address: SocketAddr) -> Result<(), String> {
    match UdpSocket::bind(address) {
        Err(error) if error.kind() == ErrorKind::AddrInUse => Ok(()),
        Err(error) => Err(format!("Nobody can listen on {address}: {error}")),
        Ok(_) => Err(format!("Geyserite takes no players, UDP port {} is not in use", address.port())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn external_signaling_needs_the_port_of_nethernet() {
        let folder = tempfile::tempdir().unwrap();
        let taken = UdpSocket::bind("127.0.0.1:0").unwrap();
        announce(folder.path(), Some(Probe::Udp(taken.local_addr().unwrap()))).unwrap();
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
                announce(folder.path(), Some(probe)).unwrap();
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
        announce(folder.path(), Some(Probe::Udp(taken.local_addr().unwrap()))).unwrap();
        check(folder.path()).unwrap();
        // After a stop, when somebody else can have the port
        announce(folder.path(), None).unwrap();
        assert!(check(folder.path()).is_err());
    }

    #[test]
    fn every_address_survives_the_file() {
        let folder = tempfile::tempdir().unwrap();
        for address in ["0.0.0.0:19132", "[::]:1", "[2001:db8:1111:2222:3333:4444:5555:6666%4294967295]:65535"] {
            let address = address.parse().unwrap();
            for probe in [Probe::Http(address), Probe::Https(address), Probe::Udp(address)] {
                announce(folder.path(), Some(probe)).unwrap();
                assert_eq!(Probe::parse(&fs::read_to_string(file(folder.path())).unwrap()), Some(probe));
            }
        }
        for broken in ["", "udp", "udp 1", "other 127.0.0.1:1"] {
            fs::write(file(folder.path()), broken).unwrap();
            assert_eq!(check(folder.path()).unwrap_err(), "The file for the health check is broken");
        }
    }
}
