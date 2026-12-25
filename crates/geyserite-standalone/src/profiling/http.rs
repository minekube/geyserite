//! The same over HTTP, for tools on this machine: `/stats`, `/heap`, `/heap.txt`,
//! `/cpu?seconds=30`, `/cpu.txt?seconds=30` and `/cpu.pb?seconds=30`
//!
//! No Java counterpart: the JVM has tools of its own for this, like Flight Recorder.

use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::timeout;

use super::command::MAXIMUM_SECONDS;
use super::{cpu, heap, statistics};

const DEFAULT_SECONDS: u64 = 30;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);
const MAXIMUM_REQUEST_SIZE: u64 = 8 * 1024;

/// The port, which is off without this. It is not in the config, whose file is the same as in Java.
const PORT_VARIABLE: &str = "GEYSER_PROFILING_PORT";

/// Listens if the environment names a port
pub async fn serve_if_wanted(folder: PathBuf) {
    let Ok(port) = std::env::var(PORT_VARIABLE) else { return };
    let served = match port.parse() {
        Ok(port) => serve(port, folder).await,
        Err(error) => Err(error.into()),
    };
    if let Err(error) = served {
        tracing::warn!("{PORT_VARIABLE} is ignored: {error}");
    }
}

/// Listens on the loopback address and never on another one
async fn serve(port: u16, folder: PathBuf) -> anyhow::Result<()> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await?;
    tracing::info!("Profiles are available at http://{}", listener.local_addr()?);
    tokio::spawn(async move {
        loop {
            match listener.accept().await {
                Ok((stream, _)) => {
                    let folder = folder.clone();
                    tokio::spawn(async move { answer(stream, folder).await });
                }
                // Too many open files, for example
                Err(_) => tokio::time::sleep(Duration::from_secs(1)).await,
            }
        }
    });
    Ok(())
}

async fn answer(mut stream: TcpStream, folder: PathBuf) {
    let Ok(Ok(request)) = timeout(REQUEST_TIMEOUT, read_request(&mut stream)).await else { return };
    // A profile takes its time, which must not stop the players
    let result = tokio::task::spawn_blocking(move || respond(&request, &folder)).await;
    let (status, content_type, body) = match result {
        Ok(Ok(response)) => response,
        Ok(Err(error)) => ("500 Internal Server Error", "text/plain", format!("{error}\n").into_bytes()),
        Err(_) => return,
    };
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    if stream.write_all(head.as_bytes()).await.is_ok() && stream.write_all(&body).await.is_ok() {
        let _ = stream.shutdown().await;
    }
}

struct Request {
    method: String,
    target: String,
    host: String,
}

async fn read_request(stream: &mut TcpStream) -> std::io::Result<Request> {
    let mut lines = BufReader::new(stream.take(MAXIMUM_REQUEST_SIZE)).lines();
    let first = lines.next_line().await?.unwrap_or_default();
    let mut parts = first.split(' ').map(str::to_owned);
    let mut request = Request {
        method: parts.next().unwrap_or_default(),
        target: parts.next().unwrap_or_default(),
        host: String::new(),
    };
    while let Some(line) = lines.next_line().await?.filter(|line| !line.is_empty()) {
        if let Some((name, value)) = line.split_once(':') {
            if name.eq_ignore_ascii_case("host") {
                request.host = value.trim().to_owned();
            }
        }
    }
    Ok(request)
}

type Response = (&'static str, &'static str, Vec<u8>);

fn respond(request: &Request, folder: &Path) -> anyhow::Result<Response> {
    const OK: &str = "200 OK";
    const SVG: &str = "image/svg+xml";
    let refuse = |status, reason: &str| Ok((status, "text/plain", format!("{reason}\n").into_bytes()));

    // A website could point its own name to this machine to read the answers
    let host = request.host.rsplit_once(':').map_or(request.host.as_str(), |(host, _)| host);
    if !matches!(host, "localhost" | "127.0.0.1") {
        return refuse("403 Forbidden", "Only for this machine");
    }
    if request.method != "GET" {
        return refuse("405 Method Not Allowed", "Only GET is supported");
    }

    let (path, query) = request.target.split_once('?').unwrap_or((&request.target, ""));
    let seconds = match query.strip_prefix("seconds=") {
        Some(seconds) => seconds.parse().unwrap_or(0),
        None => DEFAULT_SECONDS,
    };
    if !(1..=MAXIMUM_SECONDS).contains(&seconds) {
        return refuse("400 Bad Request", "The seconds are out of range");
    }
    let record = || cpu::record(Duration::from_secs(seconds));
    Ok(match path {
        "/stats" => (OK, "text/plain", statistics().into_bytes()),
        "/heap" => (OK, SVG, heap::flamegraph(folder)?),
        "/heap.txt" => (OK, "text/plain", heap::functions(folder)?.into_bytes()),
        "/cpu" => (OK, SVG, record()?.flamegraph),
        "/cpu.txt" => (OK, "text/plain", cpu::functions(Duration::from_secs(seconds))?.into_bytes()),
        "/cpu.pb" => (OK, "application/octet-stream", record()?.pprof),
        _ => return refuse("404 Not Found", "There are /stats, /heap, /heap.txt, /cpu, /cpu.txt and /cpu.pb"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn get(target: &str, host: &str) -> Response {
        let request = Request { method: "GET".into(), target: target.into(), host: host.into() };
        respond(&request, &std::env::temp_dir()).unwrap()
    }

    #[test]
    fn refuses_other_hosts_and_unknown_paths() {
        assert_eq!(get("/stats", "example.com").0, "403 Forbidden");
        assert_eq!(get("/stats", "").0, "403 Forbidden");
        assert_eq!(get("/", "localhost:1").0, "404 Not Found");
        assert_eq!(get("/cpu?seconds=0", "localhost").0, "400 Bad Request");
        assert_eq!(get("/cpu?seconds=100000", "127.0.0.1:6060").0, "400 Bad Request");
    }

    #[tokio::test]
    async fn answers_over_the_network() {
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        serve(port, std::env::temp_dir()).await.unwrap();
        let mut stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        stream.write_all(b"GET /stats HTTP/1.1\r\nHost: localhost\r\n\r\n").await.unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).await.unwrap();
        assert!(response.starts_with("HTTP/1.1 200 OK\r\n"), "{response}");
        assert!(response.contains("Sessions: 0"), "{response}");
    }
}
