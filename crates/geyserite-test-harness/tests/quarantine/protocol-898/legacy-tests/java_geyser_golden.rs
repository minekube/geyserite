//! Tests using the real Java Geyser capture as golden reference
//!
//! This module tests against a real packet capture from Java Geyser
//! to ensure Geyserite produces identical behavior.

use geyserite_test_harness::{
    capture::Capture,
    comparator::check_spawn_sequence,
    Direction, Protocol,
};
use std::path::PathBuf;

fn golden_file_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("golden_files")
        .join(name)
}

/// Load the full Java Geyser session capture
async fn load_java_geyser_capture() -> Capture {
    let path = golden_file_path("java_geyser_full_session.jsonl");
    Capture::load_cached(&path)
        .await
        .expect("Failed to load Java Geyser golden file")
}

/// Test that the Java Geyser capture loads successfully
#[tokio::test]
async fn test_java_geyser_capture_loads() {
    let capture = load_java_geyser_capture().await;

    // Should have a substantial number of packets
    assert!(
        capture.len() > 1000,
        "Expected many packets, got {}",
        capture.len()
    );

    println!("Loaded {} packets from Java Geyser capture", capture.len());
}

/// Test packet counts by direction
#[tokio::test]
async fn test_java_geyser_packet_counts() {
    let capture = load_java_geyser_capture().await;
    let counts = capture.packet_counts();

    println!("Packet counts:");
    println!("  C→P (client to proxy): {}", counts.client_to_proxy);
    println!("  P→C (proxy to client): {}", counts.proxy_to_client);
    println!("  P→S (proxy to server): {}", counts.proxy_to_server);
    println!("  S→P (server to proxy): {}", counts.server_to_proxy);

    // Verify we have packets in expected directions
    assert!(counts.client_to_proxy > 0, "Should have C→P packets");
    assert!(counts.proxy_to_client > 0, "Should have P→C packets");
    assert!(counts.proxy_to_server > 0, "Should have P→S packets");
    // Note: S→P may be 0 if agent hook didn't capture these
}

/// Test that SetLocalPlayerAsInitialized was captured
#[tokio::test]
async fn test_java_geyser_has_set_local_player_initialized() {
    let capture = load_java_geyser_capture().await;

    let slpi = capture.find_packet("SetLocalPlayerAsInitializedPacket");
    assert!(
        slpi.is_some(),
        "Java Geyser capture should have SetLocalPlayerAsInitializedPacket"
    );

    let slpi = slpi.unwrap();
    assert_eq!(
        slpi.direction,
        Direction::ClientToProxy,
        "SetLocalPlayerAsInitialized should be C→P (from client)"
    );

    println!(
        "SetLocalPlayerAsInitialized at timestamp {}us",
        slpi.timestamp_us
    );
}

/// Test spawn sequence completeness in Java Geyser capture
#[tokio::test]
async fn test_java_geyser_spawn_sequence() {
    let capture = load_java_geyser_capture().await;
    let result = check_spawn_sequence(&capture);

    println!("Spawn sequence check:");
    println!("  Found packets: {:?}", result.found_packets);
    println!("  Missing packets: {:?}", result.missing_packets);
    println!("  Has SetLocalPlayerAsInitialized: {}", result.has_set_local_player_initialized);
    println!("  Complete: {}", result.complete);

    // Java Geyser's capture should show the client sent SetLocalPlayerAsInitialized
    assert!(
        result.has_set_local_player_initialized,
        "Java Geyser spawn should be complete with SetLocalPlayerAsInitialized"
    );
}

/// Test the login packet sequence
#[tokio::test]
async fn test_java_geyser_login_sequence() {
    let capture = load_java_geyser_capture().await;

    // First packet should be RequestNetworkSettings
    let first_c2p = capture.client_to_proxy();
    assert!(!first_c2p.is_empty(), "Should have client packets");

    let first = first_c2p[0];
    assert_eq!(
        first.packet_name, "RequestNetworkSettingsPacket",
        "First client packet should be RequestNetworkSettings"
    );

    // Should have Login packet
    assert!(
        capture.contains_packet("LoginPacket"),
        "Should have LoginPacket"
    );
}

/// Test resource pack sequence
#[tokio::test]
async fn test_java_geyser_resource_pack_flow() {
    let capture = load_java_geyser_capture().await;

    // Check for resource pack packets if they exist (server may not have resource packs)
    // The client always responds even if no packs are configured
    let has_info = capture.contains_packet("ResourcePacksInfoPacket");
    let has_response = capture.contains_packet("ResourcePackClientResponsePacket");
    let has_stack = capture.contains_packet("ResourcePackStackPacket");

    // At minimum, client should respond (even with empty response)
    // Info and Stack packets are optional if server has no resource packs
    if has_info {
        assert!(has_response, "If server sends ResourcePacksInfo, client should respond");
        assert!(has_stack, "If server sends ResourcePacksInfo, it should also send ResourcePackStack");
    }

    // Log what we found for debugging
    println!("Resource pack flow: info={}, response={}, stack={}", has_info, has_response, has_stack);
}

/// Test that we have Java protocol packets
#[tokio::test]
async fn test_java_geyser_java_packets() {
    let capture = load_java_geyser_capture().await;
    let java_packets = capture.java_entries();

    assert!(
        !java_packets.is_empty(),
        "Should have Java protocol packets"
    );

    println!("Found {} Java protocol packets", java_packets.len());

    // Check we have movement packets (most common Java packets)
    let move_packets: Vec<_> = java_packets
        .iter()
        .filter(|p| p.packet_name.contains("MovePlayer"))
        .collect();

    println!("Found {} MovePlayer packets", move_packets.len());
}

/// Test that chunk packets are present
#[tokio::test]
async fn test_java_geyser_has_chunks() {
    let capture = load_java_geyser_capture().await;

    let chunks = capture.find_all_packets("LevelChunkPacket");
    assert!(
        !chunks.is_empty(),
        "Should have LevelChunkPacket entries"
    );

    println!("Found {} LevelChunkPacket entries", chunks.len());

    // All should be P→C
    for chunk in &chunks {
        assert_eq!(
            chunk.direction,
            Direction::ProxyToClient,
            "LevelChunk should be P→C"
        );
    }
}

/// Test that capture has raw bytes (from toString() serialization)
#[tokio::test]
async fn test_java_geyser_has_data() {
    let capture = load_java_geyser_capture().await;

    // Check if any packets have raw bytes
    let with_data: Vec<_> = capture
        .entries
        .iter()
        .filter(|e| e.data.has_raw_bytes())
        .take(5)
        .collect();

    assert!(
        !with_data.is_empty(),
        "Should have packets with data"
    );

    for entry in with_data {
        let bytes = entry.data.as_raw_bytes().unwrap();
        println!(
            "{}: {} bytes of data",
            entry.packet_name,
            bytes.len()
        );
    }
}

/// Test timing of key packets
#[tokio::test]
async fn test_java_geyser_packet_timing() {
    let capture = load_java_geyser_capture().await;

    // Find key packet timestamps
    let request_network = capture.find_packet("RequestNetworkSettingsPacket");
    let login = capture.find_packet("LoginPacket");
    let slpi = capture.find_packet("SetLocalPlayerAsInitializedPacket");

    if let (Some(rn), Some(lg), Some(sp)) = (request_network, login, slpi) {
        let login_time_ms = (lg.timestamp_us - rn.timestamp_us) / 1000;
        let spawn_time_ms = (sp.timestamp_us - rn.timestamp_us) / 1000;

        println!("Login packet at: {}ms after start", login_time_ms);
        println!("SetLocalPlayerAsInitialized at: {}ms after start", spawn_time_ms);

        // Verify ordering
        assert!(
            rn.timestamp_us < lg.timestamp_us,
            "RequestNetwork should be before Login"
        );
        assert!(
            lg.timestamp_us < sp.timestamp_us,
            "Login should be before SetLocalPlayerAsInitialized"
        );
    }
}

/// Test unique packet names for analysis
#[tokio::test]
async fn test_java_geyser_packet_names() {
    let capture = load_java_geyser_capture().await;

    let names = capture.unique_packet_names();
    println!("Unique packet types: {}", names.len());

    for name in &names {
        let count = capture.find_all_packets(name).len();
        if count > 10 {
            println!("  {}: {} packets", name, count);
        }
    }
}

/// Test that the capture can be used for replay
#[tokio::test]
async fn test_java_geyser_replay_ready() {
    let capture = load_java_geyser_capture().await;

    // For replay, we need:
    // 1. Client inputs (C→P) - to replay to Geyserite
    // 2. Server responses (S→P) - to feed as mock server responses

    let client_inputs = capture.client_to_proxy();
    let _server_responses = capture.server_to_proxy();

    assert!(
        !client_inputs.is_empty(),
        "Need client inputs for replay"
    );

    println!("Replay inputs available:");
    println!("  Client packets: {}", client_inputs.len());

    // Log first 10 client packets
    println!("First 10 client packets:");
    for entry in client_inputs.iter().take(10) {
        println!(
            "  {}us: {}",
            entry.timestamp_us, entry.packet_name
        );
    }
}
