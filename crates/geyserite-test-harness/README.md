# Geyserite Test Harness

E2E testing infrastructure for Geyserite with packet replay capability.

## Purpose

This crate provides tools for:
1. Recording correct Java Geyser packet sessions
2. Replaying captured packets against Geyserite
3. Comparing actual vs expected packet sequences
4. Detecting regressions in protocol translation

## Architecture

```
┌─────────────────┐          ┌─────────────────┐
│ golden.jsonl    │          │  Rust Test      │
│ (reference)     │◀────────▶│  Harness        │
└─────────────────┘          └────────┬────────┘
                                      │
        ┌─────────────────────────────┼─────────────────────────┐
        │                             │                         │
        ▼                             ▼                         ▼
┌───────────────┐           ┌─────────────────┐       ┌─────────────┐
│ Mock Bedrock  │◀─────────▶│    Geyserite    │◀─────▶│ Mock Java   │
│ Client        │ Bedrock   │    (under test) │ Java  │ Server      │
└───────────────┘ packets   └─────────────────┘       └─────────────┘
```

## Modules

- **capture** - Load and parse JSONL packet captures
- **comparator** - Compare packet sequences, detect divergences
- **mock_bedrock** - Mock Bedrock client for sending/receiving packets
- **mock_java** - Mock Java server with pre-configured responses
- **harness** - Orchestrates replay sessions

## Usage

### Loading a Capture

```rust
use geyserite_test_harness::Capture;

let capture = Capture::load("captures/session.jsonl").await?;
println!("Loaded {} packets", capture.len());

// Filter by direction
let client_packets = capture.client_to_proxy();
let server_responses = capture.proxy_to_client();

// Find specific packets
if let Some(login) = capture.find_packet("Login") {
    println!("Login packet size: {} bytes", login.size_bytes);
}
```

### Comparing Captures

```rust
use geyserite_test_harness::{Capture, Comparator, CompareConfig};

let reference = Capture::load("golden/expected.jsonl").await?;
let actual = Capture::load("captures/actual.jsonl").await?;

let comparator = Comparator::new();
let result = comparator.compare(&reference, &actual);

if result.all_match() {
    println!("All packets match!");
} else {
    println!("Divergences found: {:?}", result.divergences);
}
```

### Checking Spawn Sequence

```rust
use geyserite_test_harness::comparator::check_spawn_sequence;

let capture = Capture::load("session.jsonl").await?;
let result = check_spawn_sequence(&capture);

if result.has_set_local_player_initialized {
    println!("Spawn completed successfully!");
} else {
    println!("Missing packets: {:?}", result.missing_packets);
}
```

## Running Tests

```bash
cargo test -p geyserite-test-harness
```

## Golden Files

Test golden files are stored in `tests/golden_files/`:
- `login_sequence.jsonl` - Reference login/spawn sequence

To create new golden files from a capture:
```bash
# Extract first N packets from a capture
cat captures/session.jsonl | jq -c '.' | head -50 > tests/golden_files/new_golden.jsonl
```

## Capture Format

Captures use JSONL format (one JSON object per line):

```json
{"ts":26549,"dir":"C→P","proto":"Bedrock","id":193,"name":"RequestNetworkSettings","state":"WaitingForNetworkSettings","size":4,"data":[0,0,3,130]}
```

Fields:
- `ts` - Timestamp in microseconds since session start
- `dir` - Direction: `C→P`, `P→C`, `P→S`, or `S→P`
- `proto` - Protocol: `Bedrock` or `Java`
- `id` - Packet ID
- `name` - Human-readable packet name
- `state` - Session state when captured
- `size` - Packet size in bytes
- `data` - Raw packet bytes (array) or summary object
