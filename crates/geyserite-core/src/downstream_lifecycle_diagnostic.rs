//! Test-only, PII-free downstream lifecycle diagnostics.
//!
//! This intentionally records no packet metadata, connection metadata, identity, payload, error
//! text, or clock data. The artifact is a newline-delimited JSON stream so every completed line
//! remains consumable when the process is terminated unexpectedly.
//!
//! No Java counterpart: it only serves the join tests of this repository.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Component, Path};
use std::sync::Arc;

use once_cell::sync::OnceCell;
use parking_lot::Mutex;
use serde::Serialize;

/// Schema version written to every diagnostic record.
pub const DOWNSTREAM_LIFECYCLE_SCHEMA_VERSION: u8 = 1;
const MAX_EVENTS: u64 = 256;
const MAX_BYTES: u64 = 16 * 1024;

/// The fixed terminal observations for a receive setup/receive failure.
pub const DOWNSTREAM_RECEIVE_FAILURE_TERMINAL_EVENTS: [DownstreamLifecycleEvent; 2] = [
    DownstreamLifecycleEvent::DownstreamReceiveFailed,
    DownstreamLifecycleEvent::DownstreamClosed,
];

/// The complete, closed set of lifecycle observations this diagnostic can emit.
///
/// Keep variants data-free. Adding a variant is a schema change for the artifact consumer.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DownstreamLifecycleEvent {
    TcpConnected,
    TcpConnectFailed,
    HandshakeQueued,
    LoginHelloQueued,
    LoginCompressionSeen,
    LoginFinishedSeen,
    LoginAckQueued,
    ConfigEntered,
    ClientInfoQueued,
    KnownPacksSeen,
    KnownPacksResponseQueued,
    FinishConfigSeen,
    FinishConfigAckQueued,
    GameEntered,
    GameLoginSeen,
    StartGameQueued,
    BedrockCommandRequestIngress,
    BedrockCommandRequestDecoded,
    JavaChatCommandQueued,
    JavaChatCommandWritten,
    DownstreamSendFailed,
    DownstreamReceiveFailed,
    DownstreamClosed,
}

#[derive(Serialize)]
struct Record {
    schema_version: u8,
    sequence: u64,
    event: DownstreamLifecycleEvent,
}

struct Writer {
    sink: Box<dyn ArtifactSink>,
    events: u64,
    bytes: u64,
    write_failed: bool,
}

trait ArtifactSink: Send {
    fn write_all(&mut self, bytes: &[u8]) -> io::Result<()>;
    fn sync_data(&self) -> io::Result<()>;
}

impl ArtifactSink for File {
    fn write_all(&mut self, bytes: &[u8]) -> io::Result<()> {
        Write::write_all(self, bytes)
    }

    fn sync_data(&self) -> io::Result<()> {
        File::sync_data(self)
    }
}

/// A bounded, append-only writer for a single diagnostic artifact.
pub struct DownstreamLifecycleDiagnostic {
    writer: Mutex<Writer>,
}

impl DownstreamLifecycleDiagnostic {
    /// Create a new artifact. Refusing to replace an existing path prevents accidental overwrite
    /// and ensures the configured path identifies exactly one diagnostic run.
    pub fn create(path: &Path) -> io::Result<Self> {
        let file = open_private_new(path)?;
        Ok(Self::with_sink(Box::new(file)))
    }

    #[cfg(test)]
    pub(crate) fn create_in_directory_for_test(
        directory: &Path,
        filename: &Path,
    ) -> io::Result<Self> {
        validate_artifact_filename(filename)?;
        let file = open_private_new_unchecked(&directory.join(filename))?;
        Ok(Self::with_sink(Box::new(file)))
    }

    fn with_sink(sink: Box<dyn ArtifactSink>) -> Self {
        Self {
            writer: Mutex::new(Writer {
                sink,
                events: 0,
                bytes: 0,
                write_failed: false,
            }),
        }
    }

    /// Record one lifecycle event. Write failures and capacity exhaustion deliberately remain
    /// silent: this test-only artifact must never add error text or alter connection behaviour.
    pub fn record(&self, event: DownstreamLifecycleEvent) {
        let mut writer = self.writer.lock();
        if writer.write_failed || writer.events >= MAX_EVENTS {
            return;
        }

        let sequence = writer.events + 1;
        let record = Record {
            schema_version: DOWNSTREAM_LIFECYCLE_SCHEMA_VERSION,
            sequence,
            event,
        };
        let Ok(mut encoded) = serde_json::to_vec(&record) else {
            return;
        };
        encoded.push(b'\n');
        let encoded_len = encoded.len() as u64;
        if writer.bytes.saturating_add(encoded_len) > MAX_BYTES {
            return;
        }

        if writer.sink.write_all(&encoded).is_err() {
            // A failed write can leave a partial final line. Stop here rather than append a
            // second record to that line; completed prior lines remain a valid JSONL prefix.
            writer.write_failed = true;
            return;
        }
        if writer.sink.sync_data().is_err() {
            // A completed write without a durable sync must be terminal too. Continuing could
            // report later lifecycle progress even though this record was not made durable.
            writer.write_failed = true;
            return;
        }
        writer.events = sequence;
        writer.bytes += encoded_len;
    }
}

fn open_private_new(path: &Path) -> io::Result<File> {
    validate_artifact_filename(path)?;
    open_private_new_unchecked(path)
}

fn open_private_new_unchecked(path: &Path) -> io::Result<File> {
    reject_existing_or_symlink(path)?;
    open_private_new_no_follow(path)
}

#[cfg(unix)]
fn open_private_new_no_follow(path: &Path) -> io::Result<File> {
    use std::os::unix::fs::OpenOptionsExt;

    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
}

#[cfg(not(unix))]
fn open_private_new_no_follow(path: &Path) -> io::Result<File> {
    OpenOptions::new().write(true).create_new(true).open(path)
}

/// The standalone option accepts a filename only. Refusing every directory, root, and traversal
/// component means the caller cannot direct this test artifact through a symlinked parent.
fn validate_artifact_filename(path: &Path) -> io::Result<()> {
    let mut components = path.components();
    match (components.next(), components.next()) {
        (Some(Component::Normal(_)), None) => Ok(()),
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "diagnostic path must be a new filename in the current directory",
        )),
    }
}

/// Validate the explicit standalone diagnostic filename without creating an artifact.
///
/// This is intentionally pure so the standalone CLI can reject unsafe input before it configures
/// the process-wide diagnostic singleton.
pub fn validate_downstream_lifecycle_diagnostic_filename(path: &Path) -> io::Result<()> {
    validate_artifact_filename(path)
}

/// Refuse all existing final entries before `create_new`; this includes a final symlink.
fn reject_existing_or_symlink(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(_) => Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "diagnostic artifact already exists",
        )),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

static DIAGNOSTIC: OnceCell<Arc<DownstreamLifecycleDiagnostic>> = OnceCell::new();

/// Enable the standalone test diagnostic before Geyser is initialized.
///
/// This process-wide setting is intentionally only exposed through the explicit standalone CLI
/// option. It cannot be enabled by an environment variable or a normal configuration file.
pub fn configure_downstream_lifecycle_diagnostic(path: &Path) -> io::Result<()> {
    if DIAGNOSTIC.get().is_some() {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "diagnostic already configured",
        ));
    }
    let diagnostic = Arc::new(DownstreamLifecycleDiagnostic::create(path)?);
    DIAGNOSTIC
        .set(diagnostic)
        .map_err(|_| io::Error::new(io::ErrorKind::AlreadyExists, "diagnostic already configured"))
}

/// Record an event if the explicit standalone diagnostic was enabled.
pub fn record_downstream_lifecycle(event: DownstreamLifecycleEvent) {
    if let Some(diagnostic) = DIAGNOSTIC.get() {
        diagnostic.record(event);
    }
}

/// Record the closed receive-failure terminal sequence without exposing failure detail.
pub fn record_downstream_receive_failure_terminal() {
    for event in DOWNSTREAM_RECEIVE_FAILURE_TERMINAL_EVENTS {
        record_downstream_lifecycle(event);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn records(path: &Path) -> Vec<serde_json::Value> {
        fs::read_to_string(path)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    fn diagnostic_in(directory: &Path, filename: &str) -> DownstreamLifecycleDiagnostic {
        DownstreamLifecycleDiagnostic::create_in_directory_for_test(directory, Path::new(filename)).unwrap()
    }

    #[test]
    fn schema_is_fixed_and_has_no_runtime_values() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("diagnostic.jsonl");
        let diagnostic = diagnostic_in(dir.path(), "diagnostic.jsonl");
        diagnostic.record(DownstreamLifecycleEvent::LoginFinishedSeen);

        let record = records(&path).pop().unwrap();
        let object = record.as_object().unwrap();
        assert_eq!(object.len(), 3);
        assert_eq!(record["schema_version"], DOWNSTREAM_LIFECYCLE_SCHEMA_VERSION);
        assert_eq!(record["sequence"], 1);
        assert_eq!(record["event"], "login_finished_seen");
        let encoded = record.to_string();
        for forbidden in ["timestamp", "error", "packet", "host", "identity", "uuid", "xuid", "locale", "payload"] {
            assert!(!encoded.contains(forbidden));
        }
    }

    #[test]
    fn duplicate_events_are_retained_in_mutex_serialized_order() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("diagnostic.jsonl");
        let diagnostic = diagnostic_in(dir.path(), "diagnostic.jsonl");
        diagnostic.record(DownstreamLifecycleEvent::TcpConnected);
        diagnostic.record(DownstreamLifecycleEvent::TcpConnected);
        diagnostic.record(DownstreamLifecycleEvent::HandshakeQueued);

        let records = records(&path);
        assert_eq!(records.len(), 3);
        assert_eq!(records[0]["sequence"], 1);
        assert_eq!(records[1]["sequence"], 2);
        assert_eq!(records[2]["sequence"], 3);
        assert_eq!(records[0]["event"], "tcp_connected");
        assert_eq!(records[1]["event"], "tcp_connected");
        assert_eq!(records[2]["event"], "handshake_queued");
    }

    #[test]
    fn concurrent_duplicate_events_have_one_contiguous_order() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("concurrent.jsonl");
        let diagnostic = Arc::new(diagnostic_in(dir.path(), "concurrent.jsonl"));
        let workers = 8;
        let events_per_worker = 8;

        std::thread::scope(|scope| {
            for _ in 0..workers {
                let diagnostic = Arc::clone(&diagnostic);
                scope.spawn(move || {
                    for _ in 0..events_per_worker {
                        diagnostic.record(DownstreamLifecycleEvent::TcpConnected);
                    }
                });
            }
        });

        let records = records(&path);
        assert_eq!(records.len(), workers * events_per_worker);
        for (index, record) in records.iter().enumerate() {
            assert_eq!(record["sequence"], index as u64 + 1);
            assert_eq!(record["event"], "tcp_connected");
        }
    }

    #[test]
    fn refuses_to_replace_an_existing_path() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("existing.jsonl");
        fs::write(&path, "keep\n").unwrap();

        assert!(DownstreamLifecycleDiagnostic::create_in_directory_for_test(dir.path(), Path::new("existing.jsonl")).is_err());
        assert_eq!(fs::read_to_string(path).unwrap(), "keep\n");
    }

    #[cfg(unix)]
    #[test]
    fn artifact_is_owner_read_write_only() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("private.jsonl");
        let _diagnostic = diagnostic_in(dir.path(), "private.jsonl");
        assert_eq!(fs::metadata(path).unwrap().permissions().mode() & 0o777, 0o600);
    }

    #[test]
    fn bounds_event_count_and_artifact_size() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("bounded.jsonl");
        let diagnostic = diagnostic_in(dir.path(), "bounded.jsonl");
        for _ in 0..(MAX_EVENTS + 10) {
            diagnostic.record(DownstreamLifecycleEvent::TcpConnected);
        }

        let metadata = fs::metadata(&path).unwrap();
        assert!(metadata.len() <= MAX_BYTES);
        assert_eq!(records(&path).len() as u64, MAX_EVENTS);
    }

    #[cfg(unix)]
    #[test]
    fn rejects_parent_components_including_symlinked_parents() {
        use std::os::unix::fs::symlink;

        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("target");
        fs::create_dir(&target).unwrap();
        let parent_link = dir.path().join("parent-link");
        symlink(&target, &parent_link).unwrap();

        assert!(DownstreamLifecycleDiagnostic::create(&parent_link.join("artifact.jsonl")).is_err());
        assert!(DownstreamLifecycleDiagnostic::create(Path::new("../artifact.jsonl")).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn refuses_a_final_symlink_without_touching_its_target() {
        use std::os::unix::fs::symlink;

        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("target.jsonl");
        fs::write(&target, "keep\n").unwrap();
        let final_link = dir.path().join("artifact.jsonl");
        symlink(&target, &final_link).unwrap();

        assert!(DownstreamLifecycleDiagnostic::create_in_directory_for_test(dir.path(), Path::new("artifact.jsonl")).is_err());
        assert_eq!(fs::read_to_string(target).unwrap(), "keep\n");
    }

    struct FailingSyncSink {
        writes: Arc<AtomicUsize>,
    }

    impl ArtifactSink for FailingSyncSink {
        fn write_all(&mut self, _bytes: &[u8]) -> io::Result<()> {
            self.writes.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }

        fn sync_data(&self) -> io::Result<()> {
            Err(io::Error::new(
                io::ErrorKind::Other,
                "forced sync failure",
            ))
        }
    }

    #[test]
    fn sync_failure_is_terminal_and_prevents_a_second_record() {
        let writes = Arc::new(AtomicUsize::new(0));
        let diagnostic = DownstreamLifecycleDiagnostic::with_sink(Box::new(FailingSyncSink {
            writes: Arc::clone(&writes),
        }));

        diagnostic.record(DownstreamLifecycleEvent::TcpConnected);
        diagnostic.record(DownstreamLifecycleEvent::HandshakeQueued);

        let writer = diagnostic.writer.lock();
        assert!(writer.write_failed);
        assert_eq!(writer.events, 0);
        assert_eq!(writes.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn terminal_receive_failure_sequence_is_failure_then_close() {
        assert_eq!(
            DOWNSTREAM_RECEIVE_FAILURE_TERMINAL_EVENTS,
            [
                DownstreamLifecycleEvent::DownstreamReceiveFailed,
                DownstreamLifecycleEvent::DownstreamClosed,
            ]
        );
    }

    #[test]
    fn command_lifecycle_is_fixed_unique_and_ordered_without_command_data() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("command-lifecycle.jsonl");
        let diagnostic = diagnostic_in(dir.path(), "command-lifecycle.jsonl");

        let expected = [
            DownstreamLifecycleEvent::BedrockCommandRequestIngress,
            DownstreamLifecycleEvent::BedrockCommandRequestDecoded,
            DownstreamLifecycleEvent::JavaChatCommandQueued,
            DownstreamLifecycleEvent::JavaChatCommandWritten,
        ];
        for event in expected {
            diagnostic.record(event);
        }

        let records = records(&path);
        assert_eq!(records.len(), expected.len());
        let events: Vec<_> = records
            .iter()
            .map(|record| record["event"].as_str().unwrap())
            .collect();
        assert_eq!(
            events,
            vec![
                "bedrock_command_request_ingress",
                "bedrock_command_request_decoded",
                "java_chat_command_queued",
                "java_chat_command_written",
            ]
        );
        for (index, record) in records.iter().enumerate() {
            assert_eq!(record["sequence"], index as u64 + 1);
            assert_eq!(record.as_object().unwrap().len(), 3);
        }

        let encoded = fs::read_to_string(path).unwrap();
        for forbidden in [
            "geyseritee2e",
            "marker-v1",
            "payload",
            "uuid",
            "xuid",
            "address",
            "timestamp",
            "error",
        ] {
            assert!(!encoded.contains(forbidden));
        }
    }
}
