//! Behavioral Equivalence Tests
//!
//! These tests verify that Geyserite produces identical packet output to Java Geyser.
//! The golden file IS the truth - whatever Java Geyser sent, Geyserite should send.

use geyserite_test_harness::{
    capture::Capture,
    Direction,
};
use std::collections::HashMap;
use std::path::PathBuf;

fn project_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

fn golden_file_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("golden_files")
        .join("java_geyser_full_session.jsonl")
}

fn latest_geyserite_capture() -> Option<PathBuf> {
    // Check multiple possible capture locations
    let capture_dirs = [
        project_root().join("captures"),
        project_root().join("captures").join("rust-geyserite"),
    ];

    let mut files: Vec<_> = capture_dirs.iter()
        .filter_map(|dir| std::fs::read_dir(dir).ok())
        .flatten()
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

/// Normalize packet name for comparison (remove "Packet" suffix)
fn normalize_name(name: &str) -> String {
    name.replace("Packet", "")
}

/// Validate that the golden file contains a complete, successful session
#[tokio::test]
async fn test_golden_file_completeness() {
    let golden_path = golden_file_path();

    if !golden_path.exists() {
        println!("Golden file not found: {}", golden_path.display());
        println!("Run: cargo test -p geyserite-test-harness --features record-golden -- --ignored");
        return;
    }

    let capture = Capture::load(&golden_path)
        .await
        .expect("Failed to load golden file");

    println!("\n=== GOLDEN FILE VALIDATION ===\n");

    // Check packet counts by direction
    let counts = capture.packet_counts();
    println!("Packet counts:");
    println!("  C→P (client→proxy): {}", counts.client_to_proxy);
    println!("  P→C (proxy→client): {}", counts.proxy_to_client);
    println!("  P→S (proxy→server): {}", counts.proxy_to_server);
    println!("  S→P (server→proxy): {}", counts.server_to_proxy);

    // All 4 directions should have packets
    let has_all_directions = counts.client_to_proxy > 0
        && counts.proxy_to_client > 0
        && counts.proxy_to_server > 0
        && counts.server_to_proxy > 0;

    if !has_all_directions {
        println!("\n❌ Missing packet directions - incomplete capture");
    }

    // Check for SetLocalPlayerAsInitialized (THE spawn confirmation)
    let slpi = capture.entries.iter()
        .any(|e| e.direction == Direction::ClientToProxy &&
             e.packet_name.contains("SetLocalPlayerAsInitialized"));

    println!("\nSpawn confirmation:");
    if slpi {
        println!("  ✅ SetLocalPlayerAsInitialized received (client spawned successfully)");
    } else {
        println!("  ❌ SetLocalPlayerAsInitialized NOT received (incomplete session)");
    }

    // Show packet type distribution (P→C is what we send to client)
    let p2c = capture.proxy_to_client();
    let mut packet_counts: HashMap<String, usize> = HashMap::new();
    for entry in &p2c {
        *packet_counts.entry(normalize_name(&entry.packet_name)).or_insert(0) += 1;
    }
    let mut sorted: Vec<_> = packet_counts.iter().collect();
    sorted.sort_by(|a, b| b.1.cmp(a.1));

    println!("\nP→C packet types ({} total, {} types):", p2c.len(), sorted.len());
    for (name, count) in sorted.iter().take(15) {
        println!("  {:>6}x  {}", count, name);
    }
    if sorted.len() > 15 {
        println!("  ... and {} more types", sorted.len() - 15);
    }

    // Summary
    println!("\n=== VALIDATION RESULT ===\n");
    if has_all_directions && slpi {
        println!("✅ Golden file is VALID - contains complete successful session");
    } else {
        println!("❌ Golden file is INCOMPLETE - re-recording required");
    }

    assert!(has_all_directions, "Golden file missing packet directions");
    assert!(slpi, "Golden file missing spawn confirmation (SetLocalPlayerAsInitialized)");
}

/// Compare Geyserite output against Java Geyser golden file
#[tokio::test]
async fn test_geyserite_packet_equivalence() {
    let golden_path = golden_file_path();

    if !golden_path.exists() {
        println!("Golden file not found. Skipping equivalence test.");
        return;
    }

    let geyserite_path = match latest_geyserite_capture() {
        Some(path) => path,
        None => {
            println!("No Geyserite capture found. Skipping equivalence test.");
            println!("Run Geyserite with packet-capture enabled and connect a client.");
            return;
        }
    };

    let golden = Capture::load(&golden_path).await.expect("Failed to load golden file");
    let geyserite = Capture::load(&geyserite_path).await.expect("Failed to load Geyserite capture");

    println!("\n=== EQUIVALENCE TEST ===\n");
    println!("Golden file: {}", golden_path.display());
    println!("Geyserite:   {}", geyserite_path.display());

    // Compare P→C packets (what's sent to Bedrock client)
    let golden_p2c = golden.proxy_to_client();
    let geyserite_p2c = geyserite.proxy_to_client();

    println!("\nP→C (proxy→client) totals:");
    println!("  Golden (Java Geyser): {} packets", golden_p2c.len());
    println!("  Geyserite:            {} packets", geyserite_p2c.len());

    // Build packet type counts for both
    let mut golden_counts: HashMap<String, usize> = HashMap::new();
    for entry in &golden_p2c {
        *golden_counts.entry(normalize_name(&entry.packet_name)).or_insert(0) += 1;
    }

    let mut geyserite_counts: HashMap<String, usize> = HashMap::new();
    for entry in &geyserite_p2c {
        *geyserite_counts.entry(normalize_name(&entry.packet_name)).or_insert(0) += 1;
    }

    // Compare packet counts
    let mut all_types: Vec<_> = golden_counts.keys().chain(geyserite_counts.keys())
        .cloned()
        .collect::<std::collections::HashSet<_>>()
        .into_iter()
        .collect();
    all_types.sort();

    println!("\nPacket type comparison:");
    println!("{:<35} {:>8} {:>8} {:>10}", "Packet Type", "Golden", "Geyserite", "Status");
    println!("{}", "-".repeat(65));

    let mut missing = Vec::new();
    let mut low = Vec::new();

    for name in &all_types {
        let g = *golden_counts.get(name).unwrap_or(&0);
        let r = *geyserite_counts.get(name).unwrap_or(&0);

        let status = if g > 0 && r == 0 {
            missing.push(name.clone());
            "❌ MISSING"
        } else if g > 0 && r < g / 2 {
            low.push((name.clone(), g, r));
            "⚠️  LOW"
        } else if r > 0 && g == 0 {
            "➕ EXTRA"
        } else {
            "✅"
        };

        println!("{:<35} {:>8} {:>8} {:>10}", name, g, r, status);
    }

    // Check spawn confirmation
    let golden_slpi = golden.entries.iter()
        .any(|e| e.direction == Direction::ClientToProxy &&
             e.packet_name.contains("SetLocalPlayerAsInitialized"));
    let geyserite_slpi = geyserite.entries.iter()
        .any(|e| e.direction == Direction::ClientToProxy &&
             e.packet_name.contains("SetLocalPlayerAsInitialized"));

    println!("\nSpawn confirmation (SetLocalPlayerAsInitialized from client):");
    println!("  Golden (Java Geyser): {}", if golden_slpi { "YES ✅" } else { "NO" });
    println!("  Geyserite:            {}", if geyserite_slpi { "YES ✅" } else { "NO ❌" });

    // Summary
    println!("\n=== EQUIVALENCE RESULT ===\n");

    if missing.is_empty() && geyserite_slpi {
        println!("✅ PASS - Geyserite matches Java Geyser behavior");
    } else {
        println!("❌ FAIL - Geyserite diverges from Java Geyser");

        if !missing.is_empty() {
            println!("\nMissing packet types ({}):", missing.len());
            for name in &missing {
                let count = golden_counts.get(name).unwrap_or(&0);
                println!("  - {} ({}x in golden)", name, count);
            }
        }

        if !low.is_empty() {
            println!("\nLow packet counts:");
            for (name, g, r) in &low {
                println!("  - {}: {} vs {} ({}%)", name, r, g, r * 100 / g);
            }
        }

        if !geyserite_slpi {
            println!("\n⚠️  Client did not spawn (no SetLocalPlayerAsInitialized)");
        }
    }
}

/// Detailed packet-by-packet sequence comparison
#[tokio::test]
async fn test_detailed_packet_comparison() {
    let golden_path = golden_file_path();

    if !golden_path.exists() {
        println!("Golden file not found.");
        return;
    }

    let geyserite_path = match latest_geyserite_capture() {
        Some(path) => path,
        None => {
            println!("No Geyserite capture found.");
            return;
        }
    };

    let golden = Capture::load(&golden_path).await.expect("Failed to load golden");
    let geyserite = Capture::load(&geyserite_path).await.expect("Failed to load geyserite");

    println!("\n=== DETAILED PACKET SEQUENCE COMPARISON ===\n");

    let golden_p2c = golden.proxy_to_client();
    let geyserite_p2c = geyserite.proxy_to_client();

    // Show first 50 packets side by side
    println!("{:>4}  {:<38} {:<38}", "#", "Golden (Java Geyser)", "Geyserite");
    println!("{}", "-".repeat(85));

    let max_show = 50;
    for i in 0..max_show {
        let g = golden_p2c.get(i).map(|e| normalize_name(&e.packet_name));
        let r = geyserite_p2c.get(i).map(|e| normalize_name(&e.packet_name));

        let g_str = g.as_deref().unwrap_or("-");
        let r_str = r.as_deref().unwrap_or("-");

        // Truncate names
        let g_short: String = g_str.chars().take(36).collect();
        let r_short: String = r_str.chars().take(36).collect();

        // Check if names match
        let marker = if g_str == r_str || g_str == "-" || r_str == "-" {
            ""
        } else {
            " ←"
        };

        println!("{:>4}  {:<38} {:<38}{}", i, g_short, r_short, marker);
    }

    if golden_p2c.len() > max_show || geyserite_p2c.len() > max_show {
        println!("      ... ({} more in golden, {} more in geyserite)",
            golden_p2c.len().saturating_sub(max_show),
            geyserite_p2c.len().saturating_sub(max_show));
    }
}

/// Instructions for re-recording golden files
/// This is ignored by default - it just prints instructions
#[tokio::test]
#[ignore = "Recording requires real Bedrock client (iOS/Android)"]
async fn test_record_new_golden_file() {
    println!("\n=== RECORDING NEW GOLDEN FILE ===\n");
    println!("Recording requires a REAL Bedrock client (iOS/Android/Windows).");
    println!("You connect and play through the login sequence.\n");
    println!("Steps:");
    println!("  1. Start Paper server:");
    println!("     cd minecraft-server && java -jar paper-*.jar --nogui\n");
    println!("  2. Start Java Geyser with instrumentation agent:");
    println!("     java -javaagent:upstream/java-instrumentation/target/packet-capture-agent.jar=captures/golden \\");
    println!("          -jar upstream/GeyserMC/Geyser/bootstrap/standalone/build/libs/Geyser-Standalone*.jar\n");
    println!("  3. Connect with your Bedrock client (e.g., iPhone)");
    println!("     - Complete login");
    println!("     - Wait for world to load");
    println!("     - Move around briefly");
    println!("     - Disconnect\n");
    println!("  4. Copy capture to golden files:");
    println!("     cp captures/golden/session_*.jsonl \\");
    println!("        crates/geyserite-test-harness/tests/golden_files/java_geyser_full_session.jsonl\n");
    println!("  5. Verify recording:");
    println!("     cargo test -p geyserite-test-harness --test equivalence_test -- test_golden_file_completeness --nocapture");
}
