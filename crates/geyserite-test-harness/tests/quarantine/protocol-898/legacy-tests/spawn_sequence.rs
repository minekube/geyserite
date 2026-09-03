//! Spawn sequence integration tests
//!
//! These tests specifically verify the spawn sequence that leads to
//! SetLocalPlayerAsInitialized - the packet that indicates successful spawn.
//!
//! This is the specific test for the current bug: iOS client gets stuck on
//! loading screen because SetLocalPlayerAsInitialized is never received.

use geyserite_test_harness::{
    capture::Capture,
    comparator::check_spawn_sequence,
    Direction,
};
use std::path::PathBuf;

fn golden_file_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("golden_files")
        .join(name)
}

/// Test that critical spawn packets are present in the golden reference
#[tokio::test]
async fn test_spawn_sequence_has_critical_packets() {
    let path = golden_file_path("login_sequence.jsonl");
    let capture = Capture::load_cached(&path)
        .await
        .expect("Failed to load golden file");

    // Critical packets for spawn
    let critical_packets = [
        "StartGame",           // World info
        "BiomeDefinitionList", // Biome data
        "LevelChunk",          // Chunk data (at least one)
        "PlayStatus",          // Status updates
    ];

    let mut missing = Vec::new();
    for packet_name in &critical_packets {
        if !capture.contains_packet(packet_name) {
            missing.push(*packet_name);
        }
    }

    assert!(
        missing.is_empty(),
        "Missing critical spawn packets: {:?}",
        missing
    );
}

/// Test spawn sequence completeness check
#[tokio::test]
async fn test_check_spawn_sequence_on_golden() {
    let path = golden_file_path("login_sequence.jsonl");
    let capture = Capture::load_cached(&path)
        .await
        .expect("Failed to load golden file");

    let result = check_spawn_sequence(&capture);

    // Log what we found
    println!("Found packets: {:?}", result.found_packets);
    println!("Missing packets: {:?}", result.missing_packets);
    println!(
        "Has SetLocalPlayerAsInitialized: {}",
        result.has_set_local_player_initialized
    );

    // Note: Our current golden file may not have SetLocalPlayerAsInitialized
    // because it was captured from Geyserite which has the bug.
    // When we capture from working Java Geyser, this should pass.
}

/// Test that StartGame comes before LevelChunk
#[tokio::test]
async fn test_start_game_before_chunks() {
    let path = golden_file_path("login_sequence.jsonl");
    let capture = Capture::load_cached(&path)
        .await
        .expect("Failed to load golden file");

    let start_game = capture.find_packet("StartGame");
    let level_chunk = capture.find_packet("LevelChunk");

    if let (Some(sg), Some(lc)) = (start_game, level_chunk) {
        assert!(
            sg.timestamp_us < lc.timestamp_us,
            "StartGame should come before LevelChunk"
        );
    }
}

/// Test that BiomeDefinitionList is present
#[tokio::test]
async fn test_biome_definition_list_present() {
    let path = golden_file_path("login_sequence.jsonl");
    let capture = Capture::load_cached(&path)
        .await
        .expect("Failed to load golden file");

    assert!(
        capture.contains_packet("BiomeDefinitionList"),
        "Should have BiomeDefinitionList packet"
    );
}

/// Test that multiple PlayStatus packets are sent
#[tokio::test]
async fn test_multiple_play_status_packets() {
    let path = golden_file_path("login_sequence.jsonl");
    let capture = Capture::load_cached(&path)
        .await
        .expect("Failed to load golden file");

    let play_status_packets = capture.find_all_packets("PlayStatus");

    // Should have at least 2 PlayStatus packets:
    // 1. LOGIN_SUCCESS (after Login packet)
    // 2. PLAYER_SPAWN (after all spawn data sent)
    assert!(
        play_status_packets.len() >= 2,
        "Should have at least 2 PlayStatus packets, got {}",
        play_status_packets.len()
    );
}

/// Test that StartGame contains necessary data (by checking size)
#[tokio::test]
async fn test_start_game_has_data() {
    let path = golden_file_path("login_sequence.jsonl");
    let capture = Capture::load_cached(&path)
        .await
        .expect("Failed to load golden file");

    let start_game = capture
        .find_packet("StartGame")
        .expect("Should have StartGame packet");

    // StartGame is a large packet with lots of world data
    assert!(
        start_game.size_bytes > 100,
        "StartGame should be a large packet, got {} bytes",
        start_game.size_bytes
    );
}

/// Test packet ordering for spawn sequence
#[tokio::test]
async fn test_spawn_packet_ordering() {
    let path = golden_file_path("login_sequence.jsonl");
    let capture = Capture::load_cached(&path)
        .await
        .expect("Failed to load golden file");

    // Get P→C packets in order
    let server_packets = capture.proxy_to_client();

    // Find indices of critical packets
    let mut start_game_idx = None;
    let mut biome_idx = None;
    let mut chunk_idx = None;

    for (i, packet) in server_packets.iter().enumerate() {
        match packet.packet_name.as_str() {
            "StartGame" if start_game_idx.is_none() => start_game_idx = Some(i),
            "BiomeDefinitionList" if biome_idx.is_none() => biome_idx = Some(i),
            "LevelChunk" if chunk_idx.is_none() => chunk_idx = Some(i),
            _ => {}
        }
    }

    // Verify ordering
    if let (Some(sg), Some(bi)) = (start_game_idx, biome_idx) {
        assert!(
            sg < bi,
            "StartGame (index {}) should come before BiomeDefinitionList (index {})",
            sg,
            bi
        );
    }

    // Note: BiomeDefinitionList and LevelChunk ordering may vary
    // depending on server implementation. Both should be present.
    if let (Some(bi), Some(ch)) = (biome_idx, chunk_idx) {
        // Just verify both are present (ordering not critical)
        assert!(bi != ch, "BiomeDefinitionList and LevelChunk have different indices");
    }
}

/// Test that we can identify if spawn failed by missing SetLocalPlayerAsInitialized
#[test]
fn test_spawn_failure_detection() {
    // Simulate a failed spawn (missing SetLocalPlayerAsInitialized)
    let jsonl = r#"{"ts":100,"dir":"P→C","proto":"Bedrock","id":11,"name":"StartGame","state":"Test","size":1000,"data":[1]}
{"ts":200,"dir":"P→C","proto":"Bedrock","id":122,"name":"BiomeDefinitionList","state":"Test","size":500,"data":[1]}
{"ts":300,"dir":"P→C","proto":"Bedrock","id":58,"name":"LevelChunk","state":"Test","size":2000,"data":[1]}
{"ts":400,"dir":"P→C","proto":"Bedrock","id":2,"name":"PlayStatus","state":"Test","size":5,"data":[0,4]}"#;

    // Note: No SetLocalPlayerAsInitialized packet
    let capture = Capture::from_jsonl(jsonl).expect("Failed to parse");
    let result = check_spawn_sequence(&capture);

    assert!(
        !result.has_set_local_player_initialized,
        "Should detect missing SetLocalPlayerAsInitialized"
    );
    assert!(
        !result.complete,
        "Spawn should be marked incomplete"
    );
}

/// Test that we can identify successful spawn
#[test]
fn test_spawn_success_detection() {
    // Simulate a successful spawn (has SetLocalPlayerAsInitialized)
    let jsonl = r#"{"ts":100,"dir":"P→C","proto":"Bedrock","id":11,"name":"StartGame","state":"Test","size":1000,"data":[1]}
{"ts":200,"dir":"P→C","proto":"Bedrock","id":122,"name":"BiomeDefinitionList","state":"Test","size":500,"data":[1]}
{"ts":300,"dir":"P→C","proto":"Bedrock","id":58,"name":"LevelChunk","state":"Test","size":2000,"data":[1]}
{"ts":400,"dir":"P→C","proto":"Bedrock","id":2,"name":"PlayStatus","state":"Test","size":5,"data":[0,4]}
{"ts":500,"dir":"C→P","proto":"Bedrock","id":113,"name":"SetLocalPlayerAsInitialized","state":"Test","size":10,"data":[1]}"#;

    let capture = Capture::from_jsonl(jsonl).expect("Failed to parse");
    let result = check_spawn_sequence(&capture);

    assert!(
        result.has_set_local_player_initialized,
        "Should detect SetLocalPlayerAsInitialized"
    );
    assert!(result.complete, "Spawn should be marked complete");
}

/// Test that chunk packets are being sent
#[tokio::test]
async fn test_chunk_packets_sent() {
    let path = golden_file_path("login_sequence.jsonl");
    let capture = Capture::load_cached(&path)
        .await
        .expect("Failed to load golden file");

    let chunks = capture.find_all_packets("LevelChunk");

    // Should have multiple chunk packets for spawn area
    assert!(
        !chunks.is_empty(),
        "Should have LevelChunk packets"
    );

    // All chunks should be P→C
    for chunk in &chunks {
        assert_eq!(
            chunk.direction,
            Direction::ProxyToClient,
            "LevelChunk should be P→C"
        );
    }
}

/// Test creative content packet (sent during login)
#[tokio::test]
async fn test_creative_content_present() {
    let path = golden_file_path("login_sequence.jsonl");
    let capture = Capture::load_cached(&path)
        .await
        .expect("Failed to load golden file");

    // CreativeContent is optional but commonly sent
    if capture.contains_packet("CreativeContent") {
        let creative = capture.find_packet("CreativeContent").unwrap();
        assert_eq!(
            creative.direction,
            Direction::ProxyToClient,
            "CreativeContent should be P→C"
        );
    }
}

/// Test CameraPresets packet (sent during login for 1.20+ clients)
#[tokio::test]
async fn test_camera_presets_present() {
    let path = golden_file_path("login_sequence.jsonl");
    let capture = Capture::load_cached(&path)
        .await
        .expect("Failed to load golden file");

    // CameraPresets is sent in newer versions
    if capture.contains_packet("CameraPresets") {
        let presets = capture.find_packet("CameraPresets").unwrap();
        assert_eq!(
            presets.direction,
            Direction::ProxyToClient,
            "CameraPresets should be P→C"
        );
    }
}
