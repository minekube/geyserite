//! Fail-closed policy tests for packet capture artifacts and legacy goldens.

use geyserite_core::network::DEFAULT_BEDROCK_PROTOCOL;
use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Deserialize)]
struct QuarantineManifest {
    schema: String,
    status: String,
    ci_eligible: bool,
    recorded_bedrock_protocol: i32,
    current_bedrock_protocol_at_quarantine: i32,
    reasons: Vec<String>,
    artifacts: Vec<QuarantinedArtifact>,
}

#[derive(Debug, Deserialize)]
struct QuarantinedArtifact {
    former_path: String,
    sha256: String,
}

fn tests_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests")
}

#[test]
fn active_golden_directory_contains_no_legacy_packet_artifacts() {
    let active = tests_dir().join("golden_files");
    let forbidden_names = [
        "java_geyser_full_session.jsonl.gz",
        "login_sequence.jsonl",
        "sample_session.jsonl",
    ];

    for name in forbidden_names {
        assert!(
            !active.join(name).exists(),
            "quarantined capture must not be restored as an active CI reference: {name}"
        );
    }

    for entry in std::fs::read_dir(&active).expect("active golden directory must exist") {
        let path = entry.expect("directory entry must be readable").path();
        if path.is_file() {
            let name = path.file_name().unwrap().to_string_lossy();
            assert!(
                !name.ends_with(".jsonl") && !name.ends_with(".jsonl.gz"),
                "packet artifact {name} requires a current, validated trace-v2 manifest"
            );
        }
    }
}

#[test]
fn protocol_898_manifest_is_explicitly_non_ci_and_stale() {
    let path = tests_dir().join("quarantine/protocol-898/manifest.json");
    let manifest: QuarantineManifest =
        serde_json::from_slice(&std::fs::read(path).expect("quarantine manifest must be readable"))
            .expect("quarantine manifest must be valid JSON");

    assert_eq!(manifest.schema, "geyserite.capture-quarantine-v1");
    assert_eq!(manifest.status, "quarantined");
    assert!(!manifest.ci_eligible);
    assert_eq!(manifest.recorded_bedrock_protocol, 898);
    assert_eq!(manifest.current_bedrock_protocol_at_quarantine, 2168);
    assert_ne!(manifest.recorded_bedrock_protocol, DEFAULT_BEDROCK_PROTOCOL);
    assert!(
        manifest
            .reasons
            .iter()
            .any(|reason| reason == "raw-packet-payloads"),
        "quarantine must retain the security reason"
    );
    assert_eq!(manifest.artifacts.len(), 3);

    for artifact in manifest.artifacts {
        assert!(artifact.former_path.starts_with("tests/golden_files/"));
        assert_eq!(artifact.sha256.len(), 64);
        assert!(artifact.sha256.bytes().all(|byte| byte.is_ascii_hexdigit()));
        assert!(
            !Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(artifact.former_path)
                .exists(),
            "quarantined raw artifact must be absent from the active tree"
        );
    }
}

#[test]
fn trace_v2_schema_requires_payload_redaction() {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../geyserite-debug/trace-v2.schema.json");
    let schema: serde_json::Value =
        serde_json::from_slice(&std::fs::read(path).expect("trace-v2 schema must be readable"))
            .expect("trace-v2 schema must be valid JSON");

    assert_eq!(
        schema["properties"]["schema"]["const"],
        "geyserite.trace-v2"
    );
    assert_eq!(schema["properties"]["v"]["const"], 2);
    assert_eq!(
        schema["properties"]["classification"]["const"],
        "payload-redacted"
    );
    assert_eq!(
        schema["properties"]["data"]["properties"]["kind"]["const"],
        "payload-removed"
    );
}
