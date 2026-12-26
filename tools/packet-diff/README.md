# Packet Diff Tool

> This is a local diagnostic reader, not an artifact producer. Never give it
> authentication-bearing/raw captures in CI, and do not publish its terminal or
> HTML output. There is currently no CI-eligible golden corpus. See
> [what a trace may contain](../../crates/geyserite-debug/README.md#what-a-trace-may-contain).

Compare packet capture timelines to find divergences between Geyserite and reference implementations.

## Installation

```bash
bun install
```

## Usage

### Compare Two Captures

```bash
bun run src/cli.ts compare <file1.jsonl> <file2.jsonl>
```

### Generate HTML Report

```bash
bun run src/cli.ts compare file1.jsonl file2.jsonl -o report.html
```

### Disable Normalization

```bash
bun run src/cli.ts compare file1.jsonl file2.jsonl --no-normalize
```

## Features

### Normalization

By default, the tool normalizes:
- **Timestamps**: Converted to relative offsets from first packet
- **Session IDs**: Replaced with sequential numbers
- **Platform-specific fields**: Ignored (device IDs, client random IDs)

This allows comparing captures from different sessions that should have the same packet sequence.

### Diff Detection

The tool identifies:
- **Missing packets**: Packets in file 1 but not in file 2
- **Extra packets**: Packets in file 2 but not in file 1
- **Mismatched packets**: Packets that differ in:
  - Direction (C→P, P→C, P→S, S→P)
  - Protocol (Bedrock vs Java)
  - Packet ID or name
  - Session state
  - Size
  - Packet data fields (deep comparison)

### HTML Report

The HTML report includes:
- Summary statistics
- First divergence details
- Side-by-side timeline comparison
- Color-coded differences
- Search/filter functionality
- Interactive packet inspection

## Example Output

```
Loading packet captures...
  File 1: 10 packets
  File 2: 10 packets

Comparing timelines...

=== COMPARISON RESULT ===

✗ Divergence found at packet #5
  Matching packets: 9
  Total differences: 1

First divergence at packet #5:
  File 1: ResourcePackClientResponse (ID 8) - Size: 3 bytes
  File 2: ResourcePackClientResponse (ID 8) - Size: 999 bytes

  Differences:
    size: 3 → 999
    data.size: 3 → 999
```

## Use Cases

1. **Compare Rust Geyserite vs Java Geyser**: Find protocol translation differences
2. **Regression testing**: Detect when code changes break packet sequences
3. **Golden file testing**: Validate against known-good captures
4. **Debugging**: Understand where packet flows diverge

## File Format

Input files are JSONL (JSON Lines) format with one packet per line:

```json
{"ts":21052,"dir":"C→P","proto":"Bedrock","id":193,"name":"RequestNetworkSettings","state":"WaitingForNetworkSettings","size":4,"data":{"size":4}}
```

Fields:
- `ts`: Timestamp in microseconds
- `dir`: Direction (C→P, P→C, P→S, S→P)
- `proto`: Protocol (Bedrock or Java)
- `id`: Packet ID
- `name`: Packet name
- `state`: Session state
- `size`: Size in bytes
- `data`: Packet data object
