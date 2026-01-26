//! Tests for packet sequence comparison

use geyserite_test_harness::capture::Capture;
use geyserite_test_harness::comparator::{check_spawn_sequence, CompareConfig, Comparator};

fn make_capture(jsonl: &str) -> Capture {
    Capture::from_jsonl(jsonl).expect("Failed to parse test capture")
}

#[test]
fn test_compare_identical_captures() {
    let jsonl = r#"{"ts":100,"dir":"C→P","proto":"Bedrock","id":193,"name":"RequestNetworkSettings","state":"Test","size":4,"data":[0,0,3,130]}
{"ts":200,"dir":"P→C","proto":"Bedrock","id":2,"name":"PlayStatus","state":"Test","size":5,"data":[0,0,0,0,0]}"#;

    let capture1 = make_capture(jsonl);
    let capture2 = make_capture(jsonl);

    let comparator = Comparator::new();
    let result = comparator.compare(&capture1, &capture2);

    assert!(result.all_match(), "Identical captures should match");
    assert_eq!(result.matches, 2);
    assert!(result.divergences.is_empty());
    assert_eq!(result.match_percentage(), 100.0);
}

#[test]
fn test_compare_missing_packet() {
    let jsonl1 = r#"{"ts":100,"dir":"C→P","proto":"Bedrock","id":1,"name":"A","state":"Test","size":1,"data":[1]}
{"ts":200,"dir":"C→P","proto":"Bedrock","id":2,"name":"B","state":"Test","size":1,"data":[2]}"#;

    let jsonl2 = r#"{"ts":100,"dir":"C→P","proto":"Bedrock","id":1,"name":"A","state":"Test","size":1,"data":[1]}"#;

    let reference = make_capture(jsonl1);
    let actual = make_capture(jsonl2);

    let comparator = Comparator::new();
    let result = comparator.compare(&reference, &actual);

    assert!(!result.all_match(), "Should detect missing packet");
    assert!(result.missing_packets.contains(&"B".to_string()));
}

#[test]
fn test_compare_extra_packet() {
    let jsonl1 = r#"{"ts":100,"dir":"C→P","proto":"Bedrock","id":1,"name":"A","state":"Test","size":1,"data":[1]}"#;

    let jsonl2 = r#"{"ts":100,"dir":"C→P","proto":"Bedrock","id":1,"name":"A","state":"Test","size":1,"data":[1]}
{"ts":200,"dir":"C→P","proto":"Bedrock","id":2,"name":"B","state":"Test","size":1,"data":[2]}"#;

    let reference = make_capture(jsonl1);
    let actual = make_capture(jsonl2);

    let comparator = Comparator::new();
    let result = comparator.compare(&reference, &actual);

    assert!(!result.all_match(), "Should detect extra packet");
    assert!(result.extra_packets.contains(&"B".to_string()));
}

#[test]
fn test_strict_order_comparison() {
    let jsonl1 = r#"{"ts":100,"dir":"C→P","proto":"Bedrock","id":1,"name":"A","state":"Test","size":1,"data":[1]}
{"ts":200,"dir":"C→P","proto":"Bedrock","id":2,"name":"B","state":"Test","size":1,"data":[2]}"#;

    // Same packets but reversed order
    let jsonl2 = r#"{"ts":100,"dir":"C→P","proto":"Bedrock","id":2,"name":"B","state":"Test","size":1,"data":[2]}
{"ts":200,"dir":"C→P","proto":"Bedrock","id":1,"name":"A","state":"Test","size":1,"data":[1]}"#;

    let reference = make_capture(jsonl1);
    let actual = make_capture(jsonl2);

    // Non-strict should pass (set comparison)
    let comparator = Comparator::new();
    let result = comparator.compare(&reference, &actual);
    assert!(result.all_match(), "Non-strict comparison should match");

    // Strict should fail (order matters)
    let strict_comparator = Comparator::with_config(CompareConfig::strict());
    let strict_result = strict_comparator.compare(&reference, &actual);
    assert!(!strict_result.all_match(), "Strict comparison should detect order mismatch");
}

#[test]
fn test_ignore_packets_config() {
    let jsonl1 = r#"{"ts":100,"dir":"C→P","proto":"Bedrock","id":1,"name":"A","state":"Test","size":1,"data":[1]}
{"ts":200,"dir":"C→P","proto":"Bedrock","id":999,"name":"NetworkStackLatency","state":"Test","size":1,"data":[9]}"#;

    let jsonl2 = r#"{"ts":100,"dir":"C→P","proto":"Bedrock","id":1,"name":"A","state":"Test","size":1,"data":[1]}"#;

    let reference = make_capture(jsonl1);
    let actual = make_capture(jsonl2);

    // Without ignore - should detect missing packet
    let comparator = Comparator::new();
    let result = comparator.compare(&reference, &actual);
    assert!(!result.all_match());

    // With ignore - should pass
    let config = CompareConfig::default().ignore("NetworkStackLatency");
    let comparator = Comparator::with_config(config);
    let result = comparator.compare(&reference, &actual);
    assert!(result.all_match(), "Should ignore NetworkStackLatency");
}

#[test]
fn test_compare_result_summary() {
    let jsonl = r#"{"ts":100,"dir":"C→P","proto":"Bedrock","id":1,"name":"A","state":"Test","size":1,"data":[1]}"#;
    let capture = make_capture(jsonl);

    let comparator = Comparator::new();
    let result = comparator.compare(&capture, &capture);

    let summary = result.summary();
    assert!(summary.contains("1 packets match"));
    assert!(summary.contains("100%"));
}

#[test]
fn test_check_spawn_sequence_complete() {
    // Create a capture with all critical spawn packets
    let jsonl = r#"{"ts":100,"dir":"P→C","proto":"Bedrock","id":11,"name":"StartGame","state":"Test","size":1,"data":[1]}
{"ts":200,"dir":"P→C","proto":"Bedrock","id":122,"name":"BiomeDefinitionList","state":"Test","size":1,"data":[1]}
{"ts":300,"dir":"P→C","proto":"Bedrock","id":58,"name":"LevelChunk","state":"Test","size":1,"data":[1]}
{"ts":400,"dir":"P→C","proto":"Bedrock","id":2,"name":"PlayStatus","state":"Test","size":1,"data":[1]}
{"ts":500,"dir":"C→P","proto":"Bedrock","id":113,"name":"SetLocalPlayerAsInitialized","state":"Test","size":1,"data":[1]}"#;

    let capture = make_capture(jsonl);
    let result = check_spawn_sequence(&capture);

    assert!(result.complete, "Spawn sequence should be complete");
    assert!(result.has_set_local_player_initialized);
    assert!(result.missing_packets.is_empty());
}

#[test]
fn test_check_spawn_sequence_incomplete() {
    // Missing SetLocalPlayerAsInitialized - this is the bug we're trying to catch
    let jsonl = r#"{"ts":100,"dir":"P→C","proto":"Bedrock","id":11,"name":"StartGame","state":"Test","size":1,"data":[1]}
{"ts":200,"dir":"P→C","proto":"Bedrock","id":122,"name":"BiomeDefinitionList","state":"Test","size":1,"data":[1]}
{"ts":300,"dir":"P→C","proto":"Bedrock","id":58,"name":"LevelChunk","state":"Test","size":1,"data":[1]}
{"ts":400,"dir":"P→C","proto":"Bedrock","id":2,"name":"PlayStatus","state":"Test","size":1,"data":[1]}"#;

    let capture = make_capture(jsonl);
    let result = check_spawn_sequence(&capture);

    assert!(!result.complete, "Spawn sequence should be incomplete");
    assert!(!result.has_set_local_player_initialized);
    assert!(result.missing_packets.contains(&"SetLocalPlayerAsInitialized".to_string()));
}

#[test]
fn test_first_divergence_index() {
    let jsonl1 = r#"{"ts":100,"dir":"C→P","proto":"Bedrock","id":1,"name":"A","state":"Test","size":1,"data":[1]}
{"ts":200,"dir":"C→P","proto":"Bedrock","id":2,"name":"B","state":"Test","size":1,"data":[2]}
{"ts":300,"dir":"C→P","proto":"Bedrock","id":3,"name":"C","state":"Test","size":1,"data":[3]}"#;

    // Different at index 1
    let jsonl2 = r#"{"ts":100,"dir":"C→P","proto":"Bedrock","id":1,"name":"A","state":"Test","size":1,"data":[1]}
{"ts":200,"dir":"C→P","proto":"Bedrock","id":99,"name":"X","state":"Test","size":1,"data":[99]}
{"ts":300,"dir":"C→P","proto":"Bedrock","id":3,"name":"C","state":"Test","size":1,"data":[3]}"#;

    let reference = make_capture(jsonl1);
    let actual = make_capture(jsonl2);

    let strict_comparator = Comparator::with_config(CompareConfig::strict());
    let result = strict_comparator.compare(&reference, &actual);

    assert_eq!(
        result.first_divergence_index,
        Some(1),
        "First divergence should be at index 1"
    );
}
