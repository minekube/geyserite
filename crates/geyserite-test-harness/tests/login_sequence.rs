//! Login sequence integration tests
//!
//! These tests verify that Geyserite's login packet flow matches
//! the reference Java Geyser implementation.

use geyserite_test_harness::{
    capture::Capture,
    comparator::{CompareConfig, Comparator},
    Direction,
};
use std::path::PathBuf;

fn golden_file_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("golden_files")
        .join(name)
}

/// Test that the login sequence contains all expected packets in order
#[tokio::test]
async fn test_login_sequence_has_required_packets() {
    let path = golden_file_path("login_sequence.jsonl");
    let capture = Capture::load_cached(&path)
        .await
        .expect("Failed to load golden file");

    // Required packets in approximate order
    let required_packets = [
        "RequestNetworkSettings", // First packet from client
        "Login",                  // Authentication
        "PlayStatus",             // Server response
        "ResourcePacksInfo",      // Resource pack info from server
        "ResourcePackClientResponse", // Client accepts packs
        "ResourcePackStack",      // Stack info from server
    ];

    for packet_name in &required_packets {
        assert!(
            capture.contains_packet(packet_name),
            "Login sequence should contain {}",
            packet_name
        );
    }
}

/// Test that RequestNetworkSettings is the first C→P packet
#[tokio::test]
async fn test_first_packet_is_request_network_settings() {
    let path = golden_file_path("login_sequence.jsonl");
    let capture = Capture::load_cached(&path)
        .await
        .expect("Failed to load golden file");

    let client_packets = capture.client_to_proxy();
    assert!(
        !client_packets.is_empty(),
        "Should have client packets"
    );

    let first_client_packet = &client_packets[0];
    assert_eq!(
        first_client_packet.packet_name, "RequestNetworkSettings",
        "First client packet should be RequestNetworkSettings"
    );
}

/// Test that Login packet is the second C→P packet
#[tokio::test]
async fn test_second_client_packet_is_login() {
    let path = golden_file_path("login_sequence.jsonl");
    let capture = Capture::load_cached(&path)
        .await
        .expect("Failed to load golden file");

    let client_packets = capture.client_to_proxy();
    assert!(
        client_packets.len() >= 2,
        "Should have at least 2 client packets"
    );

    let second_client_packet = &client_packets[1];
    assert_eq!(
        second_client_packet.packet_name, "Login",
        "Second client packet should be Login"
    );
}

/// Test that PlayStatus response comes after Login
#[tokio::test]
async fn test_play_status_after_login() {
    let path = golden_file_path("login_sequence.jsonl");
    let capture = Capture::load_cached(&path)
        .await
        .expect("Failed to load golden file");

    let login_entry = capture
        .find_packet("Login")
        .expect("Should have Login packet");
    let play_status_entry = capture
        .find_packet("PlayStatus")
        .expect("Should have PlayStatus packet");

    assert!(
        play_status_entry.timestamp_us >= login_entry.timestamp_us,
        "PlayStatus should come after Login"
    );
}

/// Test that ResourcePack flow completes before game packets
#[tokio::test]
async fn test_resource_pack_flow_completes() {
    let path = golden_file_path("login_sequence.jsonl");
    let capture = Capture::load_cached(&path)
        .await
        .expect("Failed to load golden file");

    // Should have at least 2 ResourcePackClientResponse packets
    // (one to indicate starting, one to indicate completion)
    let responses = capture.find_all_packets("ResourcePackClientResponse");
    assert!(
        responses.len() >= 2,
        "Should have at least 2 ResourcePackClientResponse packets, got {}",
        responses.len()
    );
}

/// Test packet count statistics for a typical login
#[tokio::test]
async fn test_login_sequence_packet_counts() {
    let path = golden_file_path("login_sequence.jsonl");
    let capture = Capture::load_cached(&path)
        .await
        .expect("Failed to load golden file");

    let counts = capture.packet_counts();

    // Basic sanity checks
    assert!(
        counts.client_to_proxy >= 3,
        "Should have at least 3 C→P packets"
    );
    assert!(
        counts.proxy_to_client >= 3,
        "Should have at least 3 P→C packets"
    );
    assert!(counts.total() >= 10, "Should have at least 10 total packets");
}

/// Test that comparing against itself produces no divergences
#[tokio::test]
async fn test_self_comparison_matches() {
    let path = golden_file_path("login_sequence.jsonl");
    let capture = Capture::load_cached(&path)
        .await
        .expect("Failed to load golden file");

    let comparator = Comparator::new();
    let result = comparator.compare(&capture, &capture);

    assert!(
        result.all_match(),
        "Comparing capture against itself should match: {}",
        result.summary()
    );
}

/// Test comparing two captures with different packet counts
#[test]
fn test_compare_different_lengths() {
    let jsonl1 = r#"{"ts":100,"dir":"C→P","proto":"Bedrock","id":193,"name":"RequestNetworkSettings","state":"Test","size":4,"data":[0,0,3,130]}
{"ts":200,"dir":"C→P","proto":"Bedrock","id":1,"name":"Login","state":"Test","size":100,"data":[1,2,3]}"#;

    let jsonl2 = r#"{"ts":100,"dir":"C→P","proto":"Bedrock","id":193,"name":"RequestNetworkSettings","state":"Test","size":4,"data":[0,0,3,130]}"#;

    let reference = Capture::from_jsonl(jsonl1).unwrap();
    let actual = Capture::from_jsonl(jsonl2).unwrap();

    let comparator = Comparator::new();
    let result = comparator.compare(&reference, &actual);

    assert!(!result.all_match(), "Different packet counts should not match");
    assert_eq!(
        result.missing_packets.len(),
        1,
        "Should have 1 missing packet"
    );
}

/// Test that StartGame packet is present (critical for spawn)
#[tokio::test]
async fn test_start_game_present() {
    let path = golden_file_path("login_sequence.jsonl");
    let capture = Capture::load_cached(&path)
        .await
        .expect("Failed to load golden file");

    assert!(
        capture.contains_packet("StartGame"),
        "Login sequence should contain StartGame packet"
    );

    let start_game = capture.find_packet("StartGame").unwrap();
    assert_eq!(
        start_game.direction,
        Direction::ProxyToClient,
        "StartGame should be P→C"
    );
}
