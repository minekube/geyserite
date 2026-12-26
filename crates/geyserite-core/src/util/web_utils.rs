//! Web utilities for HTTP requests
//!
//! Ported from: org/geysermc/geyser/util/WebUtils.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/WebUtils.java

use crate::util::web::{
    get_user_agent, ConnectError, PostError, PostResponse, RemotePackMetadata, SrvRecord, WebError, WebResult,
    DEFAULT_CONNECT_TIMEOUT, DEFAULT_READ_TIMEOUT,
};
use crate::GeyserImpl;
use geyserite_api::RemoteServer;
use hickory_resolver::net::NetError;
use hickory_resolver::proto::rr::RData;
use hickory_resolver::TokioResolver;
use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use reqwest::header::{ACCEPT, CONTENT_TYPE, RETRY_AFTER};
use reqwest::{Client, Response};
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};
use std::time::Duration;
use tracing::debug;

const JAVA_DEFAULT_PORT: u16 = 25565;
const SRV_TIMEOUT: Duration = Duration::from_secs(5);

/// One for all requests: a new one reads all root certificates, and can't use an open connection again.
fn get_client() -> &'static Client {
    static CLIENT: LazyLock<Client> = LazyLock::new(|| {
        Client::builder()
            .user_agent(get_user_agent())
            .connect_timeout(Duration::from_secs(DEFAULT_CONNECT_TIMEOUT))
            .read_timeout(Duration::from_secs(DEFAULT_READ_TIMEOUT))
            .build()
            .expect("Failed to build HTTP client")
    });
    &CLIENT
}

/// Looks up a host, and tells if that is what didn't work.
pub(crate) async fn resolve_host(host: &str, port: u16) -> Result<Vec<SocketAddr>, ConnectError> {
    match tokio::net::lookup_host((host, port)).await {
        Ok(found) => Ok(found.collect()),
        Err(error) => Err(ConnectError::UnknownHost(format!("{host}: {error}"))),
    }
}

/// The address to connect to. Java prefers IPv4 if a name has addresses of both kinds.
pub(crate) async fn resolve_address(host: &str, port: u16) -> Result<SocketAddr, ConnectError> {
    let addresses = resolve_host(host, port).await?;
    let ipv4 = addresses.iter().find(|address| address.is_ipv4());
    ipv4.or(addresses.first())
        .copied()
        .ok_or_else(|| ConnectError::UnknownHost(format!("{host} has no address")))
}

/// The address of a Java server to join. The name may have an id in front and properties behind,
/// `id@example.com?name=value`, which only counts if there is no host with the whole name.
///
/// Ported from: `NettyHelper.resolveAddress` of MCProtocolLib
pub(crate) async fn resolve_server(server: &RemoteServer) -> Result<SocketAddr, ConnectError> {
    resolve_server_with(server, system_resolver).await
}

async fn resolve_server_with(
    server: &RemoteServer,
    resolver: impl FnOnce() -> Result<TokioResolver, NetError>,
) -> Result<SocketAddr, ConnectError> {
    let error = match resolve_address(&server.address, server.port).await {
        Ok(found) => return Ok(found),
        Err(error) => error,
    };
    let Some(host) = server_host(&server.address) else { return Err(error) };
    if server.resolve_srv && server.port == JAVA_DEFAULT_PORT {
        if let Some(record) = find_srv_record_with(&host, resolver).await {
            if let Ok(found) = resolve_address(&record.target, record.port).await {
                return Ok(found);
            }
        }
    }
    if host == server.address {
        return Err(error);
    }
    resolve_address(&host, server.port).await
}

fn system_resolver() -> Result<TokioResolver, NetError> {
    TokioResolver::builder_tokio()?.build()
}

async fn find_srv_record_with(
    host: &str,
    resolver: impl FnOnce() -> Result<TokioResolver, NetError>,
) -> Option<SrvRecord> {
    let lookup = async { resolver()?.srv_lookup(format!("_minecraft._tcp.{host}")).await };
    match tokio::time::timeout(SRV_TIMEOUT, lookup).await {
        Ok(Ok(records)) => records.answers().iter().find_map(|record| match &record.data {
            RData::SRV(srv) => Some(SrvRecord {
                priority: srv.priority,
                weight: srv.weight,
                port: srv.port,
                target: srv.target.to_utf8().trim_end_matches('.').to_owned(),
            }),
            _ => None,
        }),
        // Every host without one ends up here
        Ok(Err(error)) => {
            debug!("Exception while trying to find an SRV record for the remote host: {error}");
            None
        }
        Err(_) => None,
    }
}

/// The host of an address as DNS knows it, or `None` if its letters can't be written like that. By
/// today's rules, which browsers follow too: `faß.example` stays itself, Java makes it `fass.example`.
///
/// Ported from: `NettyHelper.ServerAddress`
fn server_host(address: &str) -> Option<String> {
    let host = address.rsplit_once('?').map_or(address, |(host, _)| host);
    let host = host.split_once('@').map_or(host, |(_, host)| host);
    if host.is_ascii() {
        return Some(host.to_owned());
    }
    // Java connects to this machine instead, as that is what an empty name means
    idna::domain_to_ascii(host).ok()
}

struct HostResolver;

impl Resolve for HostResolver {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let found = resolve_host(name.as_str(), 0).await?;
            Ok(Box::new(found.into_iter()) as Addrs)
        })
    }
}

/// The error and everything that led to it, from the outside in
fn causes<'a>(
    error: &'a (dyn std::error::Error + 'static),
) -> impl Iterator<Item = &'a (dyn std::error::Error + 'static)> {
    std::iter::successors(Some(error), |error| error.source())
}

fn with_causes(error: &reqwest::Error) -> String {
    causes(error).map(ToString::to_string).collect::<Vec<_>>().join(": ")
}

fn connect_error(error: &reqwest::Error) -> ConnectError {
    let message = with_causes(error);
    let unknown = causes(error).any(|cause| {
        matches!(cause.downcast_ref(), Some(ConnectError::UnknownHost(_)))
    });
    if unknown {
        ConnectError::UnknownHost(message)
    } else {
        ConnectError::Unreachable(message)
    }
}

/// Web utility functions
///
/// Provides HTTP request functionality for fetching data from remote servers.
pub struct WebUtils;

impl WebUtils {
    /// Download JSON from a URL and deserialize to a type
    ///
    /// Based on Java's WebUtils.getJson()
    pub async fn get_json<T>(url: &str) -> WebResult<T>
    where
        T: serde::de::DeserializeOwned,
    {
        let client = get_client();
        let response = client
            .get(url)
            .send()
            .await
            .map_err(|e| Self::map_reqwest_error(e, url))?;

        Self::check_response(&response, url)?;

        response
            .json::<T>()
            .await
            .map_err(|e| WebError::Parse(format!("Failed to parse JSON from {}: {}", url, e)))
    }

    /// Download bytes from a URL
    ///
    /// Based on Java's downloading functionality
    pub async fn download_bytes(url: &str) -> WebResult<Vec<u8>> {
        let client = get_client();
        let response = client
            .get(url)
            .send()
            .await
            .map_err(|e| Self::map_reqwest_error(e, url))?;

        Self::check_response(&response, url)?;

        response
            .bytes()
            .await
            .map(|b| b.to_vec())
            .map_err(|e| WebError::Connection(format!("Failed to read bytes from {}: {}", url, e)))
    }

    /// Post JSON to a URL. Unlike the others this also gives back answers that say no.
    ///
    /// Ported from: `WebUtils.postJson`
    pub async fn post_json(url: &str, json: String) -> Result<PostResponse, PostError> {
        static CLIENT: LazyLock<Client> = LazyLock::new(|| {
            Client::builder()
                .user_agent(get_user_agent())
                .connect_timeout(Duration::from_secs(10))
                .read_timeout(Duration::from_secs(15))
                .dns_resolver(Arc::new(HostResolver))
                .build()
                .expect("Failed to build HTTP client")
        });
        let request = CLIENT
            .post(url)
            .header(CONTENT_TYPE, "application/json")
            .header(ACCEPT, "application/json")
            .body(json);
        let response = request.send().await.map_err(|error| {
            if error.is_connect() {
                PostError::Connect(connect_error(&error))
            } else {
                PostError::AfterConnect(with_causes(&error))
            }
        })?;
        let retry_after = response.headers().get(RETRY_AFTER);
        Ok(PostResponse {
            status: response.status().as_u16(),
            retry_after: retry_after.and_then(|value| value.to_str().ok()).map(str::to_string),
            body: response.text().await.map_err(|error| PostError::AfterConnect(with_causes(&error)))?,
        })
    }

    /// Get body as string from a URL (blocking)
    ///
    /// Based on Java's WebUtils.getBody()
    pub fn get_body(url: &str) -> Result<String, String> {
        // Use tokio runtime if available, otherwise create one
        let rt = tokio::runtime::Handle::try_current()
            .map(|h| {
                std::thread::scope(|s| {
                    s.spawn(|| {
                        h.block_on(async {
                            Self::get_body_async(url).await
                        })
                    })
                    .join()
                    .expect("Thread panicked")
                })
            })
            .unwrap_or_else(|_| {
                tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .expect("Failed to create tokio runtime")
                    .block_on(Self::get_body_async(url))
            });

        rt.map_err(|e| e.to_string())
    }

    /// Get body as string from a URL (async)
    async fn get_body_async(url: &str) -> WebResult<String> {
        let client = get_client();
        let response = client
            .get(url)
            .send()
            .await
            .map_err(|e| Self::map_reqwest_error(e, url))?;

        Self::check_response(&response, url)?;

        response
            .text()
            .await
            .map_err(|e| WebError::Connection(format!("Failed to read body from {}: {}", url, e)))
    }

    /// Download a file from URL and save to path
    ///
    /// Based on Java's WebUtils.downloadFile(). The file is never in memory as a whole.
    pub async fn download_file(url: &str, path: &Path) -> WebResult<()> {
        let mut response =
            get_client().get(url).send().await.map_err(|error| Self::map_reqwest_error(error, url))?;
        Self::check_response(&response, url)?;

        // Ensure parent directory exists
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| {
                WebError::Io(std::io::Error::new(
                    std::io::ErrorKind::Other,
                    format!("Failed to create directory {:?}: {}", parent, e),
                ))
            })?;
        }

        let mut file = File::create(path)?;
        while let Some(part) =
            response.chunk().await.map_err(|error| Self::map_reqwest_error(error, url))?
        {
            file.write_all(&part)?;
        }

        Ok(())
    }

    /// Post string content to a URL
    ///
    /// Based on Java's WebUtils.post()
    pub async fn post(url: &str, content: String) -> WebResult<String> {
        let client = get_client();
        let response = client
            .post(url)
            .header("Content-Type", "text/plain")
            .body(content)
            .send()
            .await
            .map_err(|e| Self::map_reqwest_error(e, url))?;

        Self::check_response(&response, url)?;

        response
            .text()
            .await
            .map_err(|e| WebError::Connection(format!("Failed to read response from {}: {}", url, e)))
    }

    /// Post form data to a URL
    ///
    /// Based on Java's WebUtils.postForm()
    pub async fn post_form(url: &str, fields: &[(&str, &str)]) -> WebResult<String> {
        let client = get_client();
        let response = client
            .post(url)
            .form(fields)
            .send()
            .await
            .map_err(|e| Self::map_reqwest_error(e, url))?;

        Self::check_response(&response, url)?;

        response
            .text()
            .await
            .map_err(|e| WebError::Connection(format!("Failed to read response from {}: {}", url, e)))
    }

    /// Get a stream of lines from a URL
    ///
    /// Based on Java's WebUtils.getLineStream()
    pub async fn get_lines(url: &str) -> WebResult<Vec<String>> {
        let body = Self::get_body_async(url).await?;
        Ok(body.lines().map(String::from).collect())
    }

    /// Where the SRV record for Java Edition of a host name points to, if it has one.
    ///
    /// Ported from: `WebUtils.findSrvRecord(GeyserImpl, String)`
    pub async fn find_srv_record(host: &str) -> Option<SrvRecord> {
        find_srv_record_with(host, system_resolver).await
    }

    /// Download a remote resource pack with caching
    ///
    /// Checks a remote pack URL to see if it is valid.
    /// If it is, it will download the pack file and return a path to it.
    ///
    /// Based on Java's WebUtils.downloadRemotePack()
    pub async fn download_remote_pack(url: &str, force: bool) -> Result<PathBuf, String> {
        let cache_dir = get_remote_pack_cache_dir();

        // Ensure cache directory exists
        fs::create_dir_all(&cache_dir)
            .map_err(|e| format!("Failed to create cache directory: {}", e))?;

        let client = get_client();
        let mut response = client
            .get(url)
            .send()
            .await
            .map_err(|e| format!("Failed to connect to {}: {}", url, e))?;

        let status = response.status();
        if status.is_client_error() || status.is_server_error() {
            return Err(format!(
                "Invalid response code from remote pack at URL: {} (code: {})",
                url,
                status.as_u16()
            ));
        }

        // Get headers
        let content_length = response
            .headers()
            .get("content-length")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(0);

        let content_type = response
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .map(String::from);

        let etag = response
            .headers()
            .get("etag")
            .and_then(|v| v.to_str().ok())
            .map(String::from);

        let last_modified = response
            .headers()
            .get("last-modified")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| parse_http_date(v))
            .unwrap_or(0);

        if content_length == 0 {
            return Err(format!(
                "Invalid content length received from remote pack at URL: {} (size: {})",
                url, content_length
            ));
        }

        if content_type.as_deref() != Some("application/zip") {
            return Err(format!(
                "Url {} tries to provide a resource pack using the {} content type, which is not supported by Bedrock edition! \
                Bedrock Edition only supports the application/zip content type.",
                url,
                content_type.as_deref().unwrap_or("unknown")
            ));
        }

        let url_hash = simple_hash(url);
        let metadata_path = cache_dir.join(format!("{}.metadata", url_hash));

        // Check if we have cached metadata and the pack hasn't changed
        if !force && metadata_path.exists() {
            if let Ok(cached) = load_pack_metadata(&metadata_path) {
                if cached.matches(content_length, etag.as_deref(), last_modified)
                    && cached.file_path.exists()
                {
                    debug!(
                        "Using cached pack ({}) for {}.",
                        cached.file_path.display(),
                        url
                    );
                    // Touch files to update last modified
                    let _ = touch_file(&cached.file_path);
                    let _ = touch_file(&metadata_path);
                    return Ok(cached.file_path);
                } else {
                    debug!(
                        "Deleting cached pack/metadata ({}) as it appears to have changed!",
                        url
                    );
                    let _ = fs::remove_file(&metadata_path);
                    let _ = fs::remove_file(&cached.file_path);
                }
            }
        }

        // Download the pack
        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);

        let download_path = cache_dir.join(format!("{}_{}.zip", url_hash, timestamp));

        // Never in memory as a whole, as a pack can be larger than what a small container has
        let mut file = File::create(&download_path)
            .map_err(|e| format!("Failed to create pack file: {}", e))?;
        let mut size = 0;
        while let Some(part) =
            response.chunk().await.map_err(|e| format!("Failed to download pack from {}: {}", url, e))?
        {
            file.write_all(&part).map_err(|e| format!("Failed to write pack file: {}", e))?;
            size += part.len();
        }

        // Verify size
        if size != content_length {
            let _ = fs::remove_file(&download_path);
            return Err(format!(
                "Size mismatch with resource pack at url: {}. Downloaded pack has {} bytes, expected {} bytes!",
                url,
                size,
                content_length
            ));
        }

        // Check if this is a zip containing a zip (some servers do this)
        // A pack can have hundreds of megabytes, and players may be online
        let unpacking = tokio::task::spawn_blocking(move || {
            check_and_extract_nested_zip(&download_path, &cache_dir, url_hash, timestamp)
        });
        let final_path = match unpacking.await.unwrap_or_else(|error| Err(error.to_string())) {
            Ok(extracted_path) => extracted_path,
            Err(e) => {
                return Err(format!("Encountered exception while reading downloaded resource pack at url: {url}: {e}"));
            }
        };

        // Save metadata
        let metadata = RemotePackMetadata::new(
            content_length,
            etag,
            last_modified,
            final_path.clone(),
        );

        if let Err(e) = save_pack_metadata(&metadata_path, &metadata) {
            // Clean up on failure
            let _ = fs::remove_file(&metadata_path);
            let _ = fs::remove_file(&final_path);
            return Err(format!("Failed to write cached pack metadata: {}", e));
        }

        debug!(
            "Successfully downloaded remote pack! URL: {} (to: {})",
            url,
            final_path.display()
        );

        Ok(final_path)
    }

    /// Map reqwest error to WebError
    fn map_reqwest_error(e: reqwest::Error, url: &str) -> WebError {
        if e.is_timeout() {
            WebError::Timeout(format!("Request to {} timed out", url))
        } else if e.is_connect() {
            WebError::Connection(format!("Failed to connect to {}: {}", url, e))
        } else if let Some(status) = e.status() {
            WebError::HttpError(status.as_u16(), e.to_string())
        } else {
            WebError::Connection(format!("Request to {} failed: {}", url, e))
        }
    }

    /// Check response status and return error if not successful
    fn check_response(response: &Response, url: &str) -> WebResult<()> {
        let status = response.status();
        if status.is_client_error() || status.is_server_error() {
            return Err(WebError::HttpError(
                status.as_u16(),
                format!("HTTP {} from {}", status, url),
            ));
        }
        Ok(())
    }
}

/// Get the remote pack cache directory
fn get_remote_pack_cache_dir() -> PathBuf {
    GeyserImpl::instance()
        .config_folder()
        .join("cache")
        .join("remote_packs")
}

/// Simple string hash for cache filenames
fn simple_hash(s: &str) -> i32 {
    let mut hash: i32 = 0;
    for c in s.chars() {
        hash = hash.wrapping_mul(31).wrapping_add(c as i32);
    }
    hash
}

/// Parse HTTP date format
fn parse_http_date(s: &str) -> Option<u64> {
    httpdate::parse_http_date(s)
        .ok()
        .map(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .flatten()
        .map(|d| d.as_secs())
}

/// Touch a file to update its modification time
fn touch_file(path: &Path) -> std::io::Result<()> {
    let file = OpenOptions::new().write(true).open(path)?;
    file.set_modified(std::time::SystemTime::now())?;
    Ok(())
}

/// Load pack metadata from cache file
fn load_pack_metadata(path: &Path) -> std::io::Result<RemotePackMetadata> {
    let file = File::open(path)?;
    let reader = BufReader::new(file);
    let lines: Vec<String> = reader.lines().collect::<Result<_, _>>()?;

    if lines.len() < 4 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "Invalid metadata format",
        ));
    }

    let size = lines[0]
        .parse()
        .map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidData, "Invalid size"))?;
    let etag = if lines[1].is_empty() {
        None
    } else {
        Some(lines[1].clone())
    };
    let last_modified = lines[2]
        .parse()
        .map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidData, "Invalid timestamp"))?;
    let file_path = PathBuf::from(&lines[3]);

    Ok(RemotePackMetadata::new(size, etag, last_modified, file_path))
}

/// Save pack metadata to cache file
fn save_pack_metadata(path: &Path, metadata: &RemotePackMetadata) -> std::io::Result<()> {
    let mut file = File::create(path)?;
    writeln!(file, "{}", metadata.size)?;
    writeln!(file, "{}", metadata.etag.as_deref().unwrap_or(""))?;
    writeln!(file, "{}", metadata.last_modified)?;
    writeln!(file, "{}", metadata.file_path.display())?;
    Ok(())
}

/// Check if a zip contains only zips and extract if so
fn check_and_extract_nested_zip(
    zip_path: &Path,
    cache_dir: &Path,
    url_hash: i32,
    timestamp: u128,
) -> Result<PathBuf, String> {
    use zip::ZipArchive;

    let file = File::open(zip_path).map_err(|e| format!("Failed to open zip: {}", e))?;
    let mut archive = ZipArchive::new(file).map_err(|e| format!("Failed to read zip: {}", e))?;

    // Check if all entries are zips
    let all_zips = (0..archive.len()).all(|i| {
        archive
            .by_index(i)
            .map(|f| f.name().ends_with(".zip"))
            .unwrap_or(false)
    });

    if !all_zips || archive.len() == 0 {
        return Ok(zip_path.to_path_buf());
    }

    // Extract the first zip
    let mut inner = archive.by_index(0).map_err(|e| format!("Failed to read inner zip: {}", e))?;
    let extracted_path = cache_dir.join(format!("{}_{}_unzipped.zip", url_hash, timestamp));

    let mut outfile = File::create(&extracted_path).map_err(|e| format!("Failed to create extracted file: {}", e))?;
    std::io::copy(&mut inner, &mut outfile).map_err(|e| format!("Failed to extract: {}", e))?;

    // Remove the original nested zip
    let _ = fs::remove_file(zip_path);

    Ok(extracted_path)
}

#[cfg(test)]
mod tests {
    use hickory_resolver::config::{ConnectionConfig, NameServerConfig, ResolverConfig};
    use hickory_resolver::net::runtime::TokioRuntimeProvider;
    use hickory_resolver::proto::op::{Message, ResponseCode};
    use hickory_resolver::proto::rr::rdata::SRV;
    use hickory_resolver::proto::rr::{Name, Record, RecordType};

    use super::*;

    #[tokio::test]
    async fn requests_to_the_same_host_share_a_connection() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        // Only answers the first connection
        let server = async {
            let (mut connection, _) = listener.accept().await.unwrap();
            for _ in 0..2 {
                let mut request = Vec::new();
                while !request.ends_with(b"\r\n\r\n") {
                    request.push(connection.read_u8().await.unwrap());
                }
                connection.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nhi").await.unwrap();
            }
        };
        let requests = async {
            for _ in 0..2 {
                assert_eq!(WebUtils::download_bytes(&url).await.unwrap(), b"hi");
                // The connection is only free once its own task was told so
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        };
        let both = async { tokio::join!(server, requests) };
        tokio::time::timeout(Duration::from_secs(5), both).await.expect("the second one has its own connection");
    }

    #[tokio::test]
    async fn the_id_and_the_properties_are_no_part_of_the_host() {
        for (address, host) in [
            ("example.com", "example.com"),
            ("id@example.com", "example.com"),
            ("id@Example.com?region=eu&debug", "Example.com"),
            ("a@b@example.com", "b@example.com"),
            ("example.com?a?b", "example.com?a"),
            ("example.com?mail=me@home", "example.com"),
            ("id@b\u{fc}cher.example?a=b", "xn--bcher-kva.example"),
            ("id@::1", "::1"),
        ] {
            assert_eq!(server_host(address).as_deref(), Some(host), "{address}");
        }

        for address in ["127.0.0.1", "id@127.0.0.1", "127.0.0.1?a=b", "id@127.0.0.1?a=b"] {
            assert_eq!(resolve_server(&server(address, 25565)).await.unwrap(), "127.0.0.1:25565".parse().unwrap(), "{address}");
        }
        assert_eq!(resolve_server(&server("id@::1", 5)).await.unwrap(), "[::1]:5".parse().unwrap());
        let unknown = resolve_server(&server(&format!("id@{}", "a".repeat(64)), 5)).await;
        assert!(matches!(unknown, Err(ConnectError::UnknownHost(_))), "{unknown:?}");
    }

    fn server(address: &str, port: u16) -> RemoteServer {
        RemoteServer { address: address.into(), port, ..Default::default() }
    }

    /// A DNS server that only knows where Java Edition is on `play.example`
    async fn dns_server() -> SocketAddr {
        let socket = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let address = socket.local_addr().unwrap();
        tokio::spawn(async move {
            let mut buf = [0; 1024];
            while let Ok((len, client)) = socket.recv_from(&mut buf).await {
                let request = Message::from_vec(&buf[..len]).unwrap();
                let query = request.queries[0].clone();
                let known = query.query_type == RecordType::SRV && query.name.to_utf8() == "_minecraft._tcp.play.example.";
                let code = if known { ResponseCode::NoError } else { ResponseCode::NXDomain };
                let mut response = Message::error_msg(request.metadata.id, request.metadata.op_code, code);
                if known {
                    let target = Name::from_ascii("127.0.0.1.").unwrap();
                    response.add_answer(Record::from_rdata(query.name.clone(), 60, RData::SRV(SRV::new(0, 5, 25570, target))));
                }
                response.add_query(query);
                socket.send_to(&response.to_vec().unwrap(), client).await.unwrap();
            }
        });
        address
    }

    fn resolver(dns: SocketAddr) -> Result<TokioResolver, NetError> {
        let mut connection = ConnectionConfig::udp();
        connection.port = dns.port();
        let config = ResolverConfig::from_parts(None, vec![], vec![NameServerConfig::new(dns.ip(), true, vec![connection])]);
        TokioResolver::builder_with_config(config, TokioRuntimeProvider::default()).build()
    }

    #[tokio::test]
    async fn follows_the_srv_record_of_a_host() {
        let dns = dns_server().await;
        let record = find_srv_record_with("play.example", || resolver(dns)).await.unwrap();
        assert_eq!((record.target.as_str(), record.port, record.weight), ("127.0.0.1", 25570, 5));
        assert!(find_srv_record_with("other.example", || resolver(dns)).await.is_none());

        // Too long for any host, so the whole name is never asked for outside of this machine
        let id = "a".repeat(64);
        let choose = |host: &str, port| RemoteServer { resolve_srv: true, ..server(&format!("{id}@{host}"), port) };
        let found = resolve_server_with(&choose("play.example", 25565), || resolver(dns)).await;
        assert_eq!(found.unwrap(), "127.0.0.1:25570".parse().unwrap());
        // Without a record it is the host itself
        let found = resolve_server_with(&choose("127.0.0.1", 25565), || resolver(dns)).await;
        assert_eq!(found.unwrap(), "127.0.0.1:25565".parse().unwrap());

        // Nobody is asked for another port, or if the extension doesn't want it
        let unasked = || -> Result<TokioResolver, NetError> { panic!("asked for an SRV record") };
        let found = resolve_server_with(&choose("127.0.0.1", 25566), unasked).await;
        assert_eq!(found.unwrap(), "127.0.0.1:25566".parse().unwrap());
        let found = resolve_server_with(&server("id@127.0.0.1", 25565), unasked).await;
        assert_eq!(found.unwrap(), "127.0.0.1:25565".parse().unwrap());
    }

    #[tokio::test]
    async fn tells_why_a_server_could_not_be_reached() {
        // Too long for any host, so this never leaves the machine
        let unknown = format!("http://{}/", "a".repeat(64));
        let error = WebUtils::post_json(&unknown, String::new()).await.unwrap_err();
        assert!(matches!(error, PostError::Connect(ConnectError::UnknownHost(_))), "{error:?}");

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        let (error, _) = tokio::join!(WebUtils::post_json(&url, String::new()), async {
            drop(listener.accept().await);
        });
        assert!(matches!(error, Err(PostError::AfterConnect(_))), "{error:?}");

        // Taken but not listening, so no other test can get this port and answer
        let taken = tokio::net::TcpSocket::new_v4().unwrap();
        taken.bind("127.0.0.1:0".parse().unwrap()).unwrap();
        let url = format!("http://{}/", taken.local_addr().unwrap());
        let error = WebUtils::post_json(&url, String::new()).await.unwrap_err();
        assert!(matches!(error, PostError::Connect(ConnectError::Unreachable(_))), "{error:?}");
    }

    #[tokio::test]
    async fn writes_downloads_to_a_file() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let content: Vec<u8> = (0..200_000u32).map(|index| index as u8).collect();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("new").join("file");
        let answers = async {
            for status in ["200 OK", "404 Not Found"] {
                let (mut stream, _) = listener.accept().await.unwrap();
                assert_ne!(stream.read(&mut [0; 4096]).await.unwrap(), 0);
                let head = format!("HTTP/1.1 {status}\r\nConnection: close\r\nContent-Length: {}\r\n\r\n", content.len());
                stream.write_all(head.as_bytes()).await.unwrap();
                // Who gets an error doesn't read the rest
                let _ = stream.write_all(&content).await;
            }
        };
        let downloads = async {
            WebUtils::download_file(&url, &path).await.unwrap();
            assert!(WebUtils::download_file(&url, &folder.path().join("missing")).await.is_err());
        };
        tokio::join!(answers, downloads);
        assert_eq!(fs::read(&path).unwrap(), content);
        assert!(!folder.path().join("missing").exists());
    }

    #[test]
    fn test_simple_hash() {
        // Should be consistent
        assert_eq!(simple_hash("test"), simple_hash("test"));
        assert_ne!(simple_hash("test"), simple_hash("other"));
    }

    #[test]
    fn test_user_agent() {
        let ua = get_user_agent();
        assert!(ua.starts_with("Geyserite/"));
    }
}
