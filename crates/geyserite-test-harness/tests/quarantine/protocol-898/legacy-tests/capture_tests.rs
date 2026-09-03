//! Tests for capture loading and analysis

use geyserite_test_harness::{Capture, Direction, Protocol};
use std::path::PathBuf;

fn golden_file_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("golden_files")
        .join(name)
}

#[tokio::test]
async fn test_load_capture_from_file() {
    let path = golden_file_path("login_sequence.jsonl");
    let capture = Capture::load_cached(&path).await.expect("Failed to load capture");

    assert!(!capture.is_empty(), "Capture should not be empty");
    assert!(capture.len() >= 10, "Capture should have at least 10 packets");
}

#[tokio::test]
async fn test_filter_by_direction() {
    let path = golden_file_path("login_sequence.jsonl");
    let capture = Capture::load_cached(&path).await.expect("Failed to load capture");

    let client_packets = capture.client_to_proxy();
    let server_packets = capture.proxy_to_client();

    assert!(!client_packets.is_empty(), "Should have client→proxy packets");

    // All client packets should have correct direction
    for entry in &client_packets {
        assert_eq!(
            entry.direction,
            Direction::ClientToProxy,
            "Packet {} has wrong direction",
            entry.packet_name
        );
    }
}

#[tokio::test]
async fn test_filter_by_protocol() {
    let path = golden_file_path("login_sequence.jsonl");
    let capture = Capture::load_cached(&path).await.expect("Failed to load capture");

    let bedrock_packets = capture.bedrock_entries();
    let java_packets = capture.java_entries();

    // Should have both Bedrock and Java packets in a full session
    assert!(!bedrock_packets.is_empty(), "Should have Bedrock packets");

    // All Bedrock packets should be Bedrock protocol
    for entry in &bedrock_packets {
        assert_eq!(
            entry.protocol,
            Protocol::Bedrock,
            "Packet {} has wrong protocol",
            entry.packet_name
        );
    }
}

#[tokio::test]
async fn test_packet_counts() {
    let path = golden_file_path("login_sequence.jsonl");
    let capture = Capture::load_cached(&path).await.expect("Failed to load capture");

    let counts = capture.packet_counts();

    assert!(counts.total() > 0, "Should have packets");
    assert!(
        counts.client_to_proxy > 0,
        "Should have client→proxy packets"
    );
}

#[tokio::test]
async fn test_find_packet() {
    let path = golden_file_path("login_sequence.jsonl");
    let capture = Capture::load_cached(&path).await.expect("Failed to load capture");

    // Look for RequestNetworkSettings - always first packet
    let rns = capture.find_packet("RequestNetworkSettings");
    assert!(
        rns.is_some(),
        "Should find RequestNetworkSettings packet"
    );

    // Login should be second packet
    let login = capture.find_packet("Login");
    assert!(login.is_some(), "Should find Login packet");
}

#[tokio::test]
async fn test_contains_packet() {
    let path = golden_file_path("login_sequence.jsonl");
    let capture = Capture::load_cached(&path).await.expect("Failed to load capture");

    assert!(
        capture.contains_packet("RequestNetworkSettings"),
        "Should contain RequestNetworkSettings"
    );
    assert!(capture.contains_packet("Login"), "Should contain Login");
    assert!(
        !capture.contains_packet("NonExistentPacket"),
        "Should not contain NonExistentPacket"
    );
}

#[tokio::test]
async fn test_unique_packet_names() {
    let path = golden_file_path("login_sequence.jsonl");
    let capture = Capture::load_cached(&path).await.expect("Failed to load capture");

    let names = capture.unique_packet_names();

    assert!(!names.is_empty(), "Should have packet names");
    assert!(
        names.contains(&"RequestNetworkSettings"),
        "Should include RequestNetworkSettings"
    );
}

#[tokio::test]
async fn test_has_raw_bytes() {
    let path = golden_file_path("login_sequence.jsonl");
    let capture = Capture::load_cached(&path).await.expect("Failed to load capture");

    // Our capture should have raw bytes
    assert!(capture.has_raw_bytes(), "Capture should have raw bytes");
}

#[test]
fn test_parse_jsonl_inline() {
    let jsonl = r#"{"ts":100,"dir":"C→P","proto":"Bedrock","id":193,"name":"RequestNetworkSettings","state":"Test","size":4,"data":[0,0,3,130]}
{"ts":200,"dir":"P→C","proto":"Bedrock","id":2,"name":"PlayStatus","state":"Test","size":5,"data":[0,0,0,0,0]}"#;

    let capture = Capture::from_jsonl(jsonl).expect("Failed to parse JSONL");

    assert_eq!(capture.len(), 2);
    assert_eq!(capture.entries[0].packet_name, "RequestNetworkSettings");
    assert_eq!(capture.entries[1].packet_name, "PlayStatus");
    assert!(capture.has_raw_bytes());
}

#[test]
fn test_empty_capture_error() {
    let result = Capture::from_jsonl("");
    assert!(result.is_err(), "Empty JSONL should error");
}

#[test]
fn test_invalid_json_error() {
    let result = Capture::from_jsonl("not valid json");
    assert!(result.is_err(), "Invalid JSON should error");
}
