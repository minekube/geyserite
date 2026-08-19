//! Compare Java Geyser vs Geyserite implementations
//!
//! This test compares packet captures from both implementations to find divergences.

use geyserite_test_harness::{
    capture::Capture,
    comparator::{Comparator, CompareConfig},
    Direction,
};
use std::path::PathBuf;

fn captures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("captures")
}

fn golden_file_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("golden_files")
        .join("java_geyser_full_session.jsonl")
}

/// Load the Java Geyser reference capture
async fn load_java_geyser() -> Capture {
    Capture::load_cached(&golden_file_path())
        .await
        .expect("Failed to load Java Geyser golden file")
}

/// Find the latest Geyserite capture file
fn find_latest_geyserite_capture() -> Option<PathBuf> {
    let captures = captures_dir();

    // Look for session_*.jsonl files (Geyserite format)
    let mut files: Vec<_> = std::fs::read_dir(&captures)
        .ok()?
        .filter_map(|e| e.ok())
        .filter(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            name.starts_with("session_") && name.ends_with(".jsonl")
        })
        .collect();

    // Sort by modification time, newest first
    files.sort_by(|a, b| {
        let a_time = a.metadata().and_then(|m| m.modified()).ok();
        let b_time = b.metadata().and_then(|m| m.modified()).ok();
        b_time.cmp(&a_time)
    });

    files.first().map(|e| e.path())
}

/// Compare P→C packet sequences between Java Geyser and Geyserite
#[tokio::test]
async fn test_compare_p2c_sequences() {
    let java_capture = load_java_geyser().await;

    // Try to find Geyserite capture
    let geyserite_path = match find_latest_geyserite_capture() {
        Some(path) => path,
        None => {
            println!("No Geyserite capture found. Run Geyserite with packet-capture enabled:");
            println!("  cargo run -p geyserite-standalone --features packet-capture -- --config config-rust.yml");
            println!("Then connect with your iPhone to capture packets.");
            return;
        }
    };

    println!("Loading Geyserite capture: {}", geyserite_path.display());
    let geyserite_capture = Capture::load_cached(&geyserite_path)
        .await
        .expect("Failed to load Geyserite capture");

    // Compare P→C packets
    let java_p2c: Vec<_> = java_capture.proxy_to_client();
    let geyserite_p2c: Vec<_> = geyserite_capture.proxy_to_client();

    println!("\n=== P→C Packet Comparison ===");
    println!("Java Geyser: {} P→C packets", java_p2c.len());
    println!("Geyserite:   {} P→C packets", geyserite_p2c.len());

    if geyserite_p2c.is_empty() {
        println!("\nWARNING: Geyserite capture has no P→C packets!");
        println!("This means Geyserite is not sending packets to the client.");
        println!("Check that packet capture is enabled for egress packets.");
        return;
    }

    // Show first 20 packets from each
    println!("\nJava Geyser P→C (first 20):");
    for (i, p) in java_p2c.iter().take(20).enumerate() {
        println!("  {:>2}. {} (id={})", i + 1, p.packet_name, p.packet_id);
    }

    println!("\nGeyserite P→C (first 20):");
    for (i, p) in geyserite_p2c.iter().take(20).enumerate() {
        println!("  {:>2}. {} (id={})", i + 1, p.packet_name, p.packet_id);
    }

    // Find first divergence
    println!("\n=== Finding First Divergence ===");
    for i in 0..std::cmp::min(java_p2c.len(), geyserite_p2c.len()) {
        let java_pkt = &java_p2c[i];
        let geyserite_pkt = &geyserite_p2c[i];

        if java_pkt.packet_name != geyserite_pkt.packet_name {
            println!(
                "DIVERGENCE at index {}:",
                i
            );
            println!("  Java Geyser: {}", java_pkt.packet_name);
            println!("  Geyserite:   {}", geyserite_pkt.packet_name);
            break;
        }
    }
}

/// Compare which packets are present in each implementation
#[tokio::test]
async fn test_compare_packet_presence() {
    let java_capture = load_java_geyser().await;

    let geyserite_path = match find_latest_geyserite_capture() {
        Some(path) => path,
        None => {
            println!("No Geyserite capture found.");
            return;
        }
    };

    let geyserite_capture = Capture::load_cached(&geyserite_path)
        .await
        .expect("Failed to load Geyserite capture");

    // Get unique P→C packet names from each
    let java_names: std::collections::HashSet<_> = java_capture
        .proxy_to_client()
        .iter()
        .map(|e| e.packet_name.as_str())
        .collect();

    let geyserite_names: std::collections::HashSet<_> = geyserite_capture
        .proxy_to_client()
        .iter()
        .map(|e| e.packet_name.as_str())
        .collect();

    println!("\n=== Packet Type Comparison ===");
    println!("Java Geyser unique P→C packets: {}", java_names.len());
    println!("Geyserite unique P→C packets:   {}", geyserite_names.len());

    // Packets in Java but not Geyserite
    let missing_in_geyserite: Vec<_> = java_names.difference(&geyserite_names).collect();
    if !missing_in_geyserite.is_empty() {
        println!("\nPackets Java sends but Geyserite doesn't:");
        for name in &missing_in_geyserite {
            let count = java_capture
                .proxy_to_client()
                .iter()
                .filter(|e| e.packet_name.as_str() == **name)
                .count();
            println!("  {} ({}x in Java)", name, count);
        }
    }

    // Packets in Geyserite but not Java
    let extra_in_geyserite: Vec<_> = geyserite_names.difference(&java_names).collect();
    if !extra_in_geyserite.is_empty() {
        println!("\nPackets Geyserite sends but Java doesn't:");
        for name in &extra_in_geyserite {
            println!("  {}", name);
        }
    }
}

/// Show the spawn sequence from both implementations
#[tokio::test]
async fn test_compare_spawn_sequences() {
    let java_capture = load_java_geyser().await;

    let geyserite_path = match find_latest_geyserite_capture() {
        Some(path) => path,
        None => {
            println!("No Geyserite capture found.");
            return;
        }
    };

    let geyserite_capture = Capture::load_cached(&geyserite_path)
        .await
        .expect("Failed to load Geyserite capture");

    // Critical spawn sequence packets
    let spawn_packets = [
        "NetworkSettings",
        "ServerToClientHandshake",
        "PlayStatus",
        "ResourcePacksInfo",
        "ResourcePackStack",
        "StartGame",
        "BiomeDefinitionList",
        "AvailableEntityIdentifiers",
        "CreativeContent",
        "CraftingData",
        "LevelChunk",
    ];

    println!("\n=== Spawn Sequence Comparison ===");
    println!("{:<30} {:>10} {:>10}", "Packet", "Java", "Geyserite");
    println!("{}", "-".repeat(52));

    for packet in &spawn_packets {
        let java_count = java_capture
            .proxy_to_client()
            .iter()
            .filter(|e| e.packet_name.contains(packet))
            .count();
        let geyserite_count = geyserite_capture
            .proxy_to_client()
            .iter()
            .filter(|e| e.packet_name.contains(packet))
            .count();

        let status = if java_count > 0 && geyserite_count == 0 {
            "MISSING"
        } else if java_count == geyserite_count {
            "OK"
        } else {
            "DIFF"
        };

        println!(
            "{:<30} {:>10} {:>10}  {}",
            packet, java_count, geyserite_count, status
        );
    }

    // Check SetLocalPlayerAsInitialized
    let java_slpi = java_capture.contains_packet("SetLocalPlayerAsInitializedPacket");
    let geyserite_slpi = geyserite_capture.contains_packet("SetLocalPlayerAsInitializedPacket")
        || geyserite_capture.contains_packet("SetLocalPlayerAsInitialized");

    println!();
    println!(
        "Client sent SetLocalPlayerAsInitialized: Java={}, Geyserite={}",
        java_slpi, geyserite_slpi
    );

    if java_slpi && !geyserite_slpi {
        println!("BUG: Client spawned with Java Geyser but NOT with Geyserite!");
    }
}

/// Detailed timeline comparison
#[tokio::test]
async fn test_compare_login_timeline() {
    let java_capture = load_java_geyser().await;

    let geyserite_path = match find_latest_geyserite_capture() {
        Some(path) => path,
        None => {
            println!("No Geyserite capture found.");
            return;
        }
    };

    let geyserite_capture = Capture::load_cached(&geyserite_path)
        .await
        .expect("Failed to load Geyserite capture");

    // Find login packet in each
    let java_login = java_capture
        .entries
        .iter()
        .find(|e| e.packet_name.contains("Login") && e.direction == Direction::ClientToProxy);
    let geyserite_login = geyserite_capture
        .entries
        .iter()
        .find(|e| e.packet_name.contains("Login") && e.direction == Direction::ClientToProxy);

    if java_login.is_none() || geyserite_login.is_none() {
        println!("Cannot compare: missing login packet");
        return;
    }

    let java_login_ts = java_login.unwrap().timestamp_us;
    let geyserite_login_ts = geyserite_login.unwrap().timestamp_us;

    println!("\n=== Post-Login P→C Packets (first 1 second) ===");
    println!("{:<40} {:<40}", "Java Geyser", "Geyserite");
    println!("{}", "-".repeat(82));

    // Get P→C packets in first second after login
    let java_post_login: Vec<_> = java_capture
        .proxy_to_client()
        .into_iter()
        .filter(|e| {
            e.timestamp_us > java_login_ts && e.timestamp_us < java_login_ts + 1_000_000
        })
        .collect();

    let geyserite_post_login: Vec<_> = geyserite_capture
        .proxy_to_client()
        .into_iter()
        .filter(|e| {
            e.timestamp_us > geyserite_login_ts && e.timestamp_us < geyserite_login_ts + 1_000_000
        })
        .collect();

    let max_len = std::cmp::max(java_post_login.len(), geyserite_post_login.len());
    for i in 0..std::cmp::min(max_len, 30) {
        let java_name = java_post_login.get(i).map(|e| e.packet_name.as_str()).unwrap_or("-");
        let geyserite_name = geyserite_post_login.get(i).map(|e| e.packet_name.as_str()).unwrap_or("-");

        let marker = if java_name != geyserite_name { " <--" } else { "" };
        println!("{:<40} {:<40}{}", java_name, geyserite_name, marker);
    }
}
