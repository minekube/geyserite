//! Replay comparison tests
//!
//! These tests replay captured packets from Java Geyser through Geyserite
//! and compare the outputs to ensure identical behavior.

use geyserite_test_harness::{
    capture::Capture,
    comparator::{Comparator, CompareConfig},
    Direction,
};
use std::path::PathBuf;

fn golden_file_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("golden_files")
        .join(name)
}

async fn load_java_geyser_capture() -> Capture {
    let path = golden_file_path("java_geyser_full_session.jsonl");
    Capture::load_cached(&path)
        .await
        .expect("Failed to load Java Geyser golden file")
}

/// Analyze what packets Java Geyser sends to client (P→C)
/// These are the expected outputs that Geyserite should produce
#[tokio::test]
async fn test_analyze_java_geyser_p2c_packets() {
    let capture = load_java_geyser_capture().await;

    // Get all P→C packets (what proxy sends to Bedrock client)
    let p2c_packets = capture.proxy_to_client();

    println!("=== Java Geyser P→C (Proxy to Client) Packets ===");
    println!("Total: {} packets", p2c_packets.len());
    println!();

    // Group by packet name and show first occurrence timestamp
    let mut packet_first_occurrence: std::collections::HashMap<&str, u64> = std::collections::HashMap::new();
    let mut packet_counts: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();

    for entry in &p2c_packets {
        packet_counts
            .entry(&entry.packet_name)
            .and_modify(|c| *c += 1)
            .or_insert(1);
        packet_first_occurrence
            .entry(&entry.packet_name)
            .or_insert(entry.timestamp_us);
    }

    // Sort by first occurrence (packet order in session)
    let mut packets_by_time: Vec<_> = packet_first_occurrence.iter().collect();
    packets_by_time.sort_by_key(|(_, ts)| *ts);

    println!("Packets in order of first occurrence:");
    for (name, first_ts) in packets_by_time.iter().take(50) {
        let count = packet_counts.get(*name).unwrap();
        println!("  {:>10}us: {} (x{})", first_ts, name, count);
    }
}

/// Analyze what packets Java Geyser sends to Java server (P→S)
/// These are the expected Java protocol outputs
#[tokio::test]
async fn test_analyze_java_geyser_p2s_packets() {
    let capture = load_java_geyser_capture().await;

    // Get all P→S packets (what proxy sends to Java server)
    let p2s_packets = capture.proxy_to_server();

    println!("=== Java Geyser P→S (Proxy to Java Server) Packets ===");
    println!("Total: {} packets", p2s_packets.len());
    println!();

    // Group by packet name
    let mut packet_counts: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();

    for entry in &p2s_packets {
        packet_counts
            .entry(&entry.packet_name)
            .and_modify(|c| *c += 1)
            .or_insert(1);
    }

    // Sort by count
    let mut packets: Vec<_> = packet_counts.iter().collect();
    packets.sort_by_key(|(_, count)| std::cmp::Reverse(*count));

    println!("Packets by frequency:");
    for (name, count) in &packets {
        println!("  {}: {}", name, count);
    }
}

/// Analyze what packets client sends (C→P) - these are replay inputs
#[tokio::test]
async fn test_analyze_java_geyser_c2p_packets() {
    let capture = load_java_geyser_capture().await;

    // Get all C→P packets (what client sends to proxy)
    let c2p_packets = capture.client_to_proxy();

    println!("=== Java Geyser C→P (Client to Proxy) Packets ===");
    println!("Total: {} packets (these are replay INPUTS)", c2p_packets.len());
    println!();

    // Show all packets in order
    println!("First 30 client packets:");
    for (i, entry) in c2p_packets.iter().take(30).enumerate() {
        println!(
            "  {:>3}. {:>10}us: {}",
            i + 1,
            entry.timestamp_us,
            entry.packet_name
        );
    }
}

/// Analyze what Java server sends (S→P) - these are mock server inputs
#[tokio::test]
async fn test_analyze_java_geyser_s2p_packets() {
    let capture = load_java_geyser_capture().await;

    // Get all S→P packets (what Java server sends to proxy)
    let s2p_packets = capture.server_to_proxy();

    println!("=== Java Geyser S→P (Java Server to Proxy) Packets ===");
    println!("Total: {} packets (these are mock server INPUTS)", s2p_packets.len());

    if s2p_packets.is_empty() {
        println!("WARNING: No S→P packets captured!");
        println!("The Java agent may not be hooking DownstreamSession.packetReceived()");
    } else {
        // Group by packet name
        let mut packet_counts: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();

        for entry in &s2p_packets {
            packet_counts
                .entry(&entry.packet_name)
                .and_modify(|c| *c += 1)
                .or_insert(1);
        }

        println!("Packets by frequency:");
        for (name, count) in &packet_counts {
            println!("  {}: {}", name, count);
        }
    }
}

/// Compare the login/spawn sequence structure
#[tokio::test]
async fn test_spawn_sequence_structure() {
    let capture = load_java_geyser_capture().await;

    // Critical packets that must be sent P→C before client can spawn
    let critical_spawn_packets = [
        "NetworkSettingsPacket",
        "ServerToClientHandshakePacket",
        "PlayStatusPacket",
        "ResourcePacksInfoPacket",
        "ResourcePackStackPacket",
        "StartGamePacket",
        "BiomeDefinitionListPacket",
        "AvailableEntityIdentifiersPacket",
        "CreativeContentPacket",
        "CraftingDataPacket",
        "LevelChunkPacket",
    ];

    let p2c = capture.proxy_to_client();

    println!("=== Spawn Sequence Analysis ===");
    println!();

    for packet_name in &critical_spawn_packets {
        let matches: Vec<_> = p2c
            .iter()
            .filter(|e| e.packet_name == *packet_name)
            .collect();

        if matches.is_empty() {
            println!("MISSING: {}", packet_name);
        } else {
            let first = matches[0];
            println!(
                "FOUND:   {} (first at {}us, {} total)",
                packet_name,
                first.timestamp_us,
                matches.len()
            );
        }
    }

    // Check for SetLocalPlayerAsInitialized from client
    let slpi: Vec<_> = capture
        .client_to_proxy()
        .into_iter()
        .filter(|e| e.packet_name.contains("SetLocalPlayerAsInitialized"))
        .collect();

    println!();
    if slpi.is_empty() {
        println!("CLIENT NEVER SENT SetLocalPlayerAsInitialized!");
    } else {
        println!(
            "CLIENT SENT SetLocalPlayerAsInitialized at {}us",
            slpi[0].timestamp_us
        );
    }
}

/// Extract the exact spawn sequence timing from Java Geyser
/// This shows the order and timing of all packets between login and spawn
#[tokio::test]
async fn test_extract_spawn_timeline() {
    let capture = load_java_geyser_capture().await;

    // Find key timestamps
    let login = capture.find_packet("LoginPacket");
    let slpi = capture
        .entries
        .iter()
        .find(|e| e.packet_name.contains("SetLocalPlayerAsInitialized"));

    if login.is_none() || slpi.is_none() {
        println!("Cannot extract timeline: missing Login or SetLocalPlayerAsInitialized");
        return;
    }

    let login_ts = login.unwrap().timestamp_us;
    let slpi_ts = slpi.unwrap().timestamp_us;

    println!("=== Spawn Timeline (Login to SetLocalPlayerAsInitialized) ===");
    println!("Login at: {}us", login_ts);
    println!("SetLocalPlayerAsInitialized at: {}us", slpi_ts);
    println!("Total spawn time: {}ms", (slpi_ts - login_ts) / 1000);
    println!();

    // Get all packets in this window
    let spawn_window: Vec<_> = capture
        .entries
        .iter()
        .filter(|e| e.timestamp_us >= login_ts && e.timestamp_us <= slpi_ts)
        .collect();

    println!("Packets in spawn window: {}", spawn_window.len());
    println!();

    // Show P→C packets (what server sends to client during spawn)
    println!("P→C packets during spawn (first 50):");
    let p2c_spawn: Vec<_> = spawn_window
        .iter()
        .filter(|e| e.direction == Direction::ProxyToClient)
        .take(50)
        .collect();

    for entry in p2c_spawn {
        let relative_ts = entry.timestamp_us - login_ts;
        println!(
            "  +{:>6}us: {} ({}b)",
            relative_ts,
            entry.packet_name,
            entry.size_bytes
        );
    }
}

/// Create a test that would compare Geyserite output against Java Geyser
/// This is a template for the actual replay test
#[tokio::test]
async fn test_comparison_template() {
    let java_capture = load_java_geyser_capture().await;

    // In a full replay test, we would:
    // 1. Start Geyserite with mock components
    // 2. Feed C→P packets from java_capture.client_to_proxy()
    // 3. Feed S→P packets from mock Java server based on java_capture.server_to_proxy()
    // 4. Capture Geyserite's P→C and P→S output
    // 5. Compare with java_capture.proxy_to_client() and java_capture.proxy_to_server()

    let c2p_count = java_capture.client_to_proxy().len();
    let p2c_count = java_capture.proxy_to_client().len();
    let p2s_count = java_capture.proxy_to_server().len();
    let s2p_count = java_capture.server_to_proxy().len();

    println!("=== Replay Test Template ===");
    println!();
    println!("INPUTS (what we feed to Geyserite):");
    println!("  C→P (client packets): {} packets", c2p_count);
    println!("  S→P (server packets): {} packets", s2p_count);
    println!();
    println!("EXPECTED OUTPUTS (what we compare against):");
    println!("  P→C (to client): {} packets", p2c_count);
    println!("  P→S (to server): {} packets", p2s_count);

    // The actual comparison would use Comparator
    let config = CompareConfig::default();
    let comparator = Comparator::with_config(config);

    // For now, just verify we have the data structure ready
    assert!(c2p_count > 0, "Need client inputs for replay");
    assert!(p2c_count > 0, "Need expected P→C outputs for comparison");
    assert!(p2s_count > 0, "Need expected P→S outputs for comparison");

    println!();
    println!("Ready for replay comparison!");
}
