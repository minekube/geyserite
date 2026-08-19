//! Diagnose spawn sequence failure
//!
//! Compares the critical spawn sequence between Java Geyser (working)
//! and Geyserite (failing) to identify the exact divergence point.

use geyserite_test_harness::{
    capture::Capture,
    Direction,
};
use std::path::PathBuf;
use std::collections::HashMap;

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

async fn load_java_geyser() -> Capture {
    Capture::load_cached(&golden_file_path())
        .await
        .expect("Failed to load Java Geyser golden file")
}

fn find_latest_geyserite_capture() -> Option<PathBuf> {
    let captures = captures_dir();
    let mut files: Vec<_> = std::fs::read_dir(&captures)
        .ok()?
        .filter_map(|e| e.ok())
        .filter(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            name.starts_with("session_") && name.ends_with(".jsonl")
        })
        .collect();

    files.sort_by(|a, b| {
        let a_time = a.metadata().and_then(|m| m.modified()).ok();
        let b_time = b.metadata().and_then(|m| m.modified()).ok();
        b_time.cmp(&a_time)
    });

    files.first().map(|e| e.path())
}

/// Critical spawn packets that MUST be sent P→C before client can spawn
const CRITICAL_SPAWN_PACKETS: &[&str] = &[
    "NetworkSettings",      // 1. Compression setup
    "ServerToClientHandshake", // 2. Encryption handshake (if enabled)
    "PlayStatus",           // 3. Login success + player spawn status
    "ResourcePacksInfo",    // 4. Resource pack info
    "ResourcePackStack",    // 5. Resource pack stack
    "StartGame",            // 6. World and player info
    "ItemComponent",        // 7. Item definitions
    "BiomeDefinitionList",  // 8. Biome definitions
    "AvailableEntityIdentifiers", // 9. Entity type registry
    "CameraPresets",        // 10. Camera system
    "CreativeContent",      // 11. Creative inventory (or placeholder)
    "LevelChunk",           // 12. World data - client needs chunks!
];

fn packet_matches(packet_name: &str, pattern: &str) -> bool {
    // Handle packet suffix variations
    packet_name.starts_with(pattern) ||
    packet_name.contains(pattern)
}

#[tokio::test]
async fn test_diagnose_spawn_sequence() {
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

    println!("\n=== SPAWN SEQUENCE DIAGNOSIS ===\n");

    let java_p2c = java_capture.proxy_to_client();
    let geyserite_p2c = geyserite_capture.proxy_to_client();

    println!("Packet counts:");
    println!("  Java Geyser P→C: {} packets", java_p2c.len());
    println!("  Geyserite P→C:   {} packets", geyserite_p2c.len());
    println!();

    // Check each critical packet
    println!("{:<35} {:>12} {:>12} {}", "Critical Packet", "Java", "Geyserite", "Status");
    println!("{}", "-".repeat(75));

    let mut missing_critical = Vec::new();

    for &packet in CRITICAL_SPAWN_PACKETS {
        let java_count = java_p2c.iter()
            .filter(|e| packet_matches(&e.packet_name, packet))
            .count();
        let geyserite_count = geyserite_p2c.iter()
            .filter(|e| packet_matches(&e.packet_name, packet))
            .count();

        let status = if geyserite_count == 0 && java_count > 0 {
            missing_critical.push(packet);
            "❌ MISSING"
        } else if geyserite_count < java_count {
            "⚠️  FEWER"
        } else {
            "✅ OK"
        };

        println!("{:<35} {:>12} {:>12} {}", packet, java_count, geyserite_count, status);
    }

    // Show diagnosis
    println!("\n=== DIAGNOSIS ===\n");

    if !missing_critical.is_empty() {
        println!("CRITICAL PACKETS MISSING FROM GEYSERITE:");
        for packet in &missing_critical {
            println!("  - {}", packet);
        }
        println!();
    }

    // Check LevelChunk specifically
    let java_chunks = java_p2c.iter()
        .filter(|e| packet_matches(&e.packet_name, "LevelChunk"))
        .count();
    let geyserite_chunks = geyserite_p2c.iter()
        .filter(|e| packet_matches(&e.packet_name, "LevelChunk"))
        .count();

    if geyserite_chunks < java_chunks / 10 {
        println!("CHUNK DEFICIT:");
        println!("  Java sends {} chunks, Geyserite only {}", java_chunks, geyserite_chunks);
        println!("  Client CANNOT spawn without sufficient world data!");
        println!();
    }

    // Check if SetLocalPlayerAsInitialized was received
    let java_slpi = java_capture.entries.iter()
        .any(|e| e.direction == Direction::ClientToProxy &&
             packet_matches(&e.packet_name, "SetLocalPlayerAsInitialized"));
    let geyserite_slpi = geyserite_capture.entries.iter()
        .any(|e| e.direction == Direction::ClientToProxy &&
             packet_matches(&e.packet_name, "SetLocalPlayerAsInitialized"));

    println!("CLIENT SPAWN STATUS:");
    println!("  Java Geyser received SetLocalPlayerAsInitialized:  {}", if java_slpi { "YES ✅" } else { "NO" });
    println!("  Geyserite received SetLocalPlayerAsInitialized:    {}", if geyserite_slpi { "YES ✅" } else { "NO ❌" });
    println!();

    // Show the first 30 P→C packets from each side by side
    println!("=== PACKET SEQUENCE COMPARISON (first 30) ===\n");
    println!("{:<40} {:<40}", "Java Geyser", "Geyserite");
    println!("{}", "-".repeat(82));

    for i in 0..30 {
        let java_pkt = java_p2c.get(i).map(|e| e.packet_name.as_str()).unwrap_or("-");
        let geyserite_pkt = geyserite_p2c.get(i).map(|e| e.packet_name.as_str()).unwrap_or("-");

        // Truncate long names
        let java_short: String = java_pkt.chars().take(38).collect();
        let geyserite_short: String = geyserite_pkt.chars().take(38).collect();

        let marker = if !packet_matches(java_pkt, &geyserite_short) &&
                       !packet_matches(geyserite_pkt, &java_short) { " ← DIFF" } else { "" };

        println!("{:<40} {:<40}{}", java_short, geyserite_short, marker);
    }

    // Conclusion
    println!("\n=== CONCLUSION ===\n");

    if !geyserite_slpi {
        println!("The Bedrock client is NOT spawning with Geyserite.");
        println!();

        if missing_critical.contains(&"NetworkSettings") {
            println!("ROOT CAUSE: NetworkSettings packet missing from capture");
            println!("  This could be a capture bug (packet sent but not recorded)");
            println!("  OR the packet is not being sent at all.");
        }

        if geyserite_chunks < 10 {
            println!("LIKELY CAUSE: Not enough LevelChunk packets sent.");
            println!("  The Java server is not sending chunks to Geyserite,");
            println!("  OR Geyserite is not translating/forwarding them.");
            println!();
            println!("NEXT STEPS:");
            println!("  1. Check if Geyserite connects to Java server successfully");
            println!("  2. Check if Java server sends chunks (need S→P capture)");
            println!("  3. Check if chunk translation is working");
        }
    }
}

/// Show packet timeline with relative timestamps
#[tokio::test]
async fn test_packet_timeline() {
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

    println!("\n=== GEYSERITE FULL PACKET TIMELINE ===\n");

    // Group by direction
    let mut c2p = Vec::new();
    let mut p2c = Vec::new();

    for entry in &geyserite_capture.entries {
        match entry.direction {
            Direction::ClientToProxy => c2p.push(entry),
            Direction::ProxyToClient => p2c.push(entry),
            _ => {}
        }
    }

    println!("Client → Proxy ({} packets):", c2p.len());
    for (i, entry) in c2p.iter().take(20).enumerate() {
        println!("  {:>3}. {:>10}us: {}", i+1, entry.timestamp_us, entry.packet_name);
    }

    println!("\nProxy → Client ({} packets):", p2c.len());
    for (i, entry) in p2c.iter().enumerate() {
        println!("  {:>3}. {:>10}us: {} (id={})", i+1, entry.timestamp_us, entry.packet_name, entry.packet_id);
    }

    // Check for Unknown packets and their IDs
    let unknown: Vec<_> = p2c.iter()
        .filter(|e| e.packet_name == "Unknown")
        .collect();

    if !unknown.is_empty() {
        println!("\nUnknown P→C packets (missing from name lookup):");
        for entry in unknown {
            println!("  id={}: captured at {}us", entry.packet_id, entry.timestamp_us);
        }
    }
}

/// Check packet ID mappings
#[tokio::test]
async fn test_check_packet_ids() {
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

    println!("\n=== PACKET ID MAPPING CHECK ===\n");

    // Build ID -> Name mapping from Java (reference)
    let mut java_id_to_name: HashMap<u32, String> = HashMap::new();
    for entry in java_capture.proxy_to_client() {
        java_id_to_name.entry(entry.packet_id)
            .or_insert_with(|| entry.packet_name.clone());
    }

    // Check Geyserite's Unknown packets against Java's mapping
    for entry in geyserite_capture.proxy_to_client() {
        if entry.packet_name == "Unknown" {
            if let Some(java_name) = java_id_to_name.get(&entry.packet_id) {
                println!("Geyserite 'Unknown' id={} is '{}' in Java", entry.packet_id, java_name);
            } else {
                println!("Geyserite 'Unknown' id={} - not in Java capture either", entry.packet_id);
            }
        }
    }

    // Show unique packet names in Geyserite with their IDs
    println!("\nGeyserite P→C packet types:");
    let mut id_name_pairs: Vec<_> = geyserite_capture.proxy_to_client()
        .iter()
        .map(|e| (e.packet_id, e.packet_name.as_str()))
        .collect();
    id_name_pairs.sort();
    id_name_pairs.dedup();

    for (id, name) in &id_name_pairs {
        let java_name = java_id_to_name.get(id).map(|s| s.as_str()).unwrap_or("N/A");
        let match_status = if name == &"Unknown" {
            format!("→ {}", java_name)
        } else if java_name.starts_with(name) || name.starts_with(&java_name.replace("Packet", "")) {
            "✓".to_string()
        } else {
            format!("≠ {}", java_name)
        };
        println!("  id={:>3}: {:30} {}", id, name, match_status);
    }
}
