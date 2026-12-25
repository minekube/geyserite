//! Web utilities for HTTP requests
//!
//! Ported from: org/geysermc/geyser/util/WebUtils.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/WebUtils.java

use std::collections::HashMap;
use std::path::PathBuf;

/// Default connection timeout in seconds
pub const DEFAULT_CONNECT_TIMEOUT: u64 = 10;
/// Default read timeout in seconds
pub const DEFAULT_READ_TIMEOUT: u64 = 10;

/// Web request error types
#[derive(Debug)]
pub enum WebError {
    /// Connection error
    Connection(String),
    /// Timeout error
    Timeout(String),
    /// HTTP error with status code
    HttpError(u16, String),
    /// IO error
    Io(std::io::Error),
    /// Parse error
    Parse(String),
    /// Invalid URL
    InvalidUrl(String),
}

impl std::fmt::Display for WebError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WebError::Connection(msg) => write!(f, "Connection error: {}", msg),
            WebError::Timeout(msg) => write!(f, "Timeout: {}", msg),
            WebError::HttpError(code, msg) => write!(f, "HTTP error {}: {}", code, msg),
            WebError::Io(e) => write!(f, "IO error: {}", e),
            WebError::Parse(msg) => write!(f, "Parse error: {}", msg),
            WebError::InvalidUrl(url) => write!(f, "Invalid URL: {}", url),
        }
    }
}

impl std::error::Error for WebError {}

impl From<std::io::Error> for WebError {
    fn from(e: std::io::Error) -> Self {
        WebError::Io(e)
    }
}

/// Why no connection to a server could be made
#[derive(Debug)]
pub enum ConnectError {
    /// `UnknownHostException`
    UnknownHost(String),
    /// `ConnectException` or `SSLException`: nobody is there, or nobody we can trust
    Unreachable(String),
    Other(String),
}

impl std::fmt::Display for ConnectError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (Self::UnknownHost(message) | Self::Unreachable(message) | Self::Other(message)) = self;
        f.write_str(message)
    }
}

impl std::error::Error for ConnectError {}

impl From<std::io::Error> for ConnectError {
    fn from(error: std::io::Error) -> Self {
        use std::io::ErrorKind::{ConnectionRefused, NetworkUnreachable};
        match error.kind() {
            ConnectionRefused | NetworkUnreachable => Self::Unreachable(error.to_string()),
            _ => Self::Other(error.to_string()),
        }
    }
}

/// Why there is no answer to a request
#[derive(Debug)]
pub enum PostError {
    Connect(ConnectError),
    /// The server was reached, but then something went wrong
    AfterConnect(String),
}

/// The answer to a request, whatever its status is
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PostResponse {
    pub status: u16,
    pub body: String,
    /// The `Retry-After` header
    pub retry_after: Option<String>,
}

impl PostResponse {
    /// The seconds to wait, or `fallback` if there is no number of them. Dates aren't supported.
    pub fn retry_after_seconds(&self, fallback: u64) -> u64 {
        let seconds = self.retry_after.as_deref().and_then(|value| value.trim().parse::<i64>().ok());
        seconds.map_or(fallback, |seconds| seconds.max(0) as u64)
    }
}

/// Result type for web operations
pub type WebResult<T> = Result<T, WebError>;

/// User agent for Geyser requests
pub fn get_user_agent() -> String {
    format!("Geyserite/{}", env!("CARGO_PKG_VERSION"))
}

/// URL encode a string
pub fn url_encode(s: &str) -> String {
    let mut result = String::new();
    for c in s.chars() {
        match c {
            'a'..='z' | 'A'..='Z' | '0'..='9' | '-' | '_' | '.' | '~' => result.push(c),
            _ => {
                for b in c.to_string().as_bytes() {
                    result.push_str(&format!("%{:02X}", b));
                }
            }
        }
    }
    result
}

/// Parse SRV record result
///
/// Returns (host, port) if found
#[derive(Debug, Clone)]
pub struct SrvRecord {
    /// Priority
    pub priority: u16,
    /// Weight
    pub weight: u16,
    /// Port
    pub port: u16,
    /// Target host
    pub target: String,
}

impl SrvRecord {
    /// Parse from a space-separated string
    pub fn from_str(s: &str) -> Option<Self> {
        let parts: Vec<&str> = s.split_whitespace().collect();
        if parts.len() >= 4 {
            Some(Self {
                priority: parts[0].parse().ok()?,
                weight: parts[1].parse().ok()?,
                port: parts[2].parse().ok()?,
                target: parts[3].trim_end_matches('.').to_string(),
            })
        } else {
            None
        }
    }
}

/// Remote pack metadata for caching
#[derive(Debug, Clone)]
pub struct RemotePackMetadata {
    /// Content size
    pub size: usize,
    /// ETag header value
    pub etag: Option<String>,
    /// Last modified timestamp
    pub last_modified: u64,
    /// Local file path
    pub file_path: PathBuf,
}

impl RemotePackMetadata {
    /// Create new metadata
    pub fn new(size: usize, etag: Option<String>, last_modified: u64, file_path: PathBuf) -> Self {
        Self {
            size,
            etag,
            last_modified,
            file_path,
        }
    }

    /// Check if this metadata matches response headers
    pub fn matches(&self, size: usize, etag: Option<&str>, last_modified: u64) -> bool {
        self.size == size
            && self.etag.as_deref() == etag
            && self.last_modified == last_modified
    }
}

/// Form data builder for POST requests
#[derive(Debug, Clone, Default)]
pub struct FormData {
    fields: HashMap<String, String>,
}

impl FormData {
    /// Create new form data
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a field
    pub fn field(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.fields.insert(key.into(), value.into());
        self
    }

    /// Encode as URL-encoded form data
    pub fn encode(&self) -> String {
        self.fields
            .iter()
            .map(|(k, v)| format!("{}={}", url_encode(k), url_encode(v)))
            .collect::<Vec<_>>()
            .join("&")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_url_encode() {
        assert_eq!(url_encode("hello"), "hello");
        assert_eq!(url_encode("hello world"), "hello%20world");
        assert_eq!(url_encode("test@example.com"), "test%40example.com");
    }

    #[test]
    fn test_srv_record() {
        let record = SrvRecord::from_str("10 5 25565 mc.example.com.").unwrap();
        assert_eq!(record.priority, 10);
        assert_eq!(record.weight, 5);
        assert_eq!(record.port, 25565);
        assert_eq!(record.target, "mc.example.com");
    }

    #[test]
    fn test_form_data() {
        let form = FormData::new()
            .field("username", "test")
            .field("password", "secret 123");

        let encoded = form.encode();
        assert!(encoded.contains("username=test"));
        assert!(encoded.contains("password=secret%20123"));
    }

    #[test]
    fn only_seconds_count_as_retry_after() {
        let seconds = |header: Option<&str>| {
            let retry_after = header.map(str::to_string);
            PostResponse { status: 429, body: String::new(), retry_after }.retry_after_seconds(30)
        };
        assert_eq!(seconds(Some(" 5 ")), 5);
        assert_eq!(seconds(Some("-5")), 0);
        assert_eq!(seconds(Some("Wed, 21 Oct 2026 07:28:00 GMT")), 30);
        assert_eq!(seconds(None), 30);
    }

    #[test]
    fn test_user_agent() {
        let ua = get_user_agent();
        assert!(ua.starts_with("Geyserite/"));
    }
}
