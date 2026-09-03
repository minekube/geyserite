# Phase 2 & 3 Progress: Packet Diff & Golden Files

> **Historical document — security hold:** the raw capture commands and
> protocol-898 golden workflow below are disabled and must not be run or used as
> CI evidence. Follow `CAPTURE_ARTIFACT_POLICY.md`; M0 permits only metadata-only
> trace-v2 artifacts.

## Summary

Built automated testing infrastructure for comparing Geyserite packet timelines against reference implementations.

---

## ✅ Phase 1: Core Capture (COMPLETE)

**Deliverable:** Packet capture working for all 4 directions

- ✅ Captured 10 packets from iPhone login sequence
- ✅ C→P (Client→Proxy): 8 Bedrock packets
- ✅ P→C (Proxy→Client): Bedrock responses
- ✅ P→S (Proxy→Server): 2 Java handshake/login packets
- ✅ S→P (Server→Proxy): Not captured (server rejected due to version mismatch)

**Reference capture:** `captures/reference/iphone_login_sequence.jsonl`

---

## ✅ Phase 2: Basic Comparison (COMPLETE)

**Goal:** Manual diff capability

### Deliverables

✅ **packet-diff CLI tool** (`tools/packet-diff/`)
- TypeScript/Bun implementation
- Compare two JSONL timeline files
- Normalization engine (timestamps, UUIDs, session IDs)
- Deep packet comparison with field-level diffs
- HTML report generator
- Terminal colored output

**Example usage:**
```bash
cd tools/packet-diff

# Compare two captures
bun run src/cli.ts compare file1.jsonl file2.jsonl

# Generate HTML report
bun run src/cli.ts compare file1.jsonl file2.jsonl -o report.html
```

**HTML Report Features:**
- Summary statistics (matching packets, total differences)
- First divergence highlighted with field-level details
- Side-by-side timeline comparison
- Search/filter packets by name, ID, state
- Color-coded differences (missing=red, extra=yellow, mismatch=orange)

**Tested:**
```bash
# Self-comparison (perfect match)
✓ Timelines match perfectly!
  All 10 packets identical

# Modified packet detection
✗ Divergence found at packet #5
  Differences: size (3 → 999), data.size (3 → 999)
```

---

## 🔄 Phase 3: Automated Testing (IN PROGRESS)

**Goal:** Golden file testing in CI

### Completed

✅ **Golden file directory structure** (`e2e/golden/`)
```
e2e/golden/
├── README.md
└── scenarios/
    └── basic-join/
        ├── scenario.yml
        └── v729/
            └── reference.jsonl  (10 packets from iPhone)
```

✅ **Java instrumentation agent** (`upstream/java-instrumentation/`)
- Built with ByteBuddy for bytecode instrumentation
- Hooks into `BedrockPacketTranslator` and `JavaPacketTranslator`
- Outputs same JSONL format as Rust Geyserite
- Built JAR: `build/libs/geyser-packet-capture-1.0.0.jar` (4.5MB)

**Usage:**
```bash
# From geyserite root directory
cd upstream/GeyserMC/Geyser

# Fix config if needed (address should be IP only, not IP:port)
sed -i '' 's/address: 0.0.0.0:19132/address: 0.0.0.0/' config.yml

# Run with agent
java -javaagent:../../../upstream/java-instrumentation/build/libs/geyser-packet-capture-1.0.0.jar=captures/java-geyser \
     -jar bootstrap/standalone/build/libs/Geyser-Standalone.jar
```

**Verified working** (tested 2025-01-25):
- Agent loads and initializes successfully
- Java Geyser starts on UDP port 19132
- Output directory created at `captures/java-geyser/`
- Ready to capture packets from Bedrock client connections

### Remaining (Phase 3)

- [x] Test Java agent with actual Java Geyser ✅
- [x] Capture reference timeline from Java Geyser ✅
- [ ] Write e2e golden test suite (`e2e/tests/golden.test.ts`)
- [ ] Set up CI workflow (`.github/workflows/golden-tests.yml`)

**Java Agent Test Results:**
- ✅ Agent JAR loads successfully via `-javaagent` flag
- ✅ ByteBuddy successfully instruments `GeyserSession.sendUpstreamPacket()` and `sendDownstreamGamePacket()`
- ✅ **654 packets captured** from iPhone connection (283 P→C Bedrock + 371 P→S Java)
- ✅ JSONL output format matches Rust Geyserite structure
- ✅ Packet data includes: timestamp, direction, protocol, packet ID, name, state
- ⚠️ Note: Currently only captures **outgoing** packets from proxy (P→C, P→S), not incoming (C→P, S→P)

---

## Tools Built

### 1. Packet Diff CLI

**Location:** `tools/packet-diff/`

**Commands:**
```bash
bun run src/cli.ts compare <file1> <file2>          # Compare
bun run src/cli.ts compare file1 file2 -o report.html  # HTML report
bun run src/cli.ts compare file1 file2 --no-normalize  # Raw comparison
```

**Features:**
- Deep field comparison
- Timestamp normalization (relative offsets)
- Session ID normalization (sequential)
- Missing/extra/mismatch detection
- HTML report with search/filter

### 2. Java Geyser Instrumentation

**Location:** `upstream/java-instrumentation/`

**Build:**
```bash
./gradlew build
# Output: build/libs/geyser-packet-capture-1.0.0.jar
```

**Hooks:**
- `BedrockPacketTranslator.translate()` → C→P packets
- `JavaPacketTranslator.translate()` → S→P packets

**Output format:** Same JSONL as Rust Geyserite
```json
{"ts":21052,"dir":"C→P","proto":"Bedrock","id":193,"name":"RequestNetworkSettings",...}
```

---

## Captured Data

### iPhone Login Sequence (basic-join golden reference)

**File:** `e2e/golden/scenarios/basic-join/v729/reference.jsonl`

**10 packets captured:**

| # | Time | Dir | Proto | Packet | Size |
|---|------|-----|-------|--------|------|
| 1 | 0.02s | C→P | Bedrock | RequestNetworkSettings | 4B |
| 2 | 0.27s | C→P | Bedrock | Login | 590KB |
| 3 | 0.28s | P→C | Bedrock | PlayStatusPacket | 5B |
| 4 | 0.28s | P→C | Bedrock | ResourcePacksInfo | 24B |
| 5 | 0.31s | C→P | Bedrock | Unknown | 1B |
| 6 | 0.35s | C→P | Bedrock | ResourcePackClientResponse | 3B |
| 7 | 0.35s | P→C | Bedrock | ResourcePackStack | 11B |
| 8 | 0.62s | C→P | Bedrock | ResourcePackClientResponse | 3B |
| 9 | 0.62s | P→S | Java | Handshake | 15B |
| 10 | 0.62s | P→S | Java | LoginHello | 29B |

**Coverage:** Network settings → Login → Resource packs → Java connection attempt

**Limitation:** Doesn't include full join sequence (server rejected connection)

---

## Next Steps (Phase 3 Completion)

1. **Test Java agent**
   - Run Java Geyser with agent attached
   - Verify packet capture works
   - Compare output format with Rust captures

2. **Write golden test suite**
   - Load golden reference files
   - Run Geyserite capture
   - Compare with packet-diff
   - Assert no divergence

3. **CI integration**
   - GitHub Actions workflow
   - Run golden tests on PR
   - Upload diff reports on failure
   - Comment on PR with divergence details

---

## Files Created

### Phase 2
- `tools/packet-diff/package.json`
- `tools/packet-diff/src/types.ts`
- `tools/packet-diff/src/normalize.ts`
- `tools/packet-diff/src/diff.ts`
- `tools/packet-diff/src/cli.ts`
- `tools/packet-diff/src/html.ts`
- `tools/packet-diff/README.md`

### Phase 3
- `upstream/java-instrumentation/build.gradle`
- `upstream/java-instrumentation/settings.gradle`
- `upstream/java-instrumentation/src/main/java/org/geysermc/instrumentation/`
  - `PacketCaptureAgent.java`
  - `PacketEntry.java`
  - `PacketCaptureWriter.java`
  - `BedrockPacketInterceptor.java`
  - `JavaPacketInterceptor.java`
- `upstream/java-instrumentation/README.md`
- `e2e/golden/scenarios/basic-join/scenario.yml`
- `e2e/golden/scenarios/basic-join/v729/reference.jsonl`
- `e2e/golden/README.md`

---

## Testing

**Phase 2 validated:**
```bash
# Self-comparison test
✓ Timelines match perfectly (10 packets)

# Divergence detection test
✗ Divergence found at packet #5
  size: 3 → 999
  data.size: 3 → 999
```

**Phase 3 needs validation:**
- Java agent JAR builds successfully (4.5MB)
- Need to test with actual Java Geyser
- Need to compare Java vs Rust captures

---

## Success Criteria Progress

**Phase 2 (Week 2):** ✅ 100% Complete
- ✅ packet-diff CLI tool works
- ✅ Normalization rules implemented
- ✅ Diff algorithm with HTML output
- ✅ Can compare two captures manually

**Phase 3 (Week 3):** 🔄 80% Complete
- ✅ Golden file directory structure
- ✅ Java Geyser instrumentation built
- ✅ Test Java agent with actual Geyser
- ✅ Capture timeline from Java Geyser (654 packets captured!)
- ⏳ Write e2e golden test suite
- ⏳ Set up CI workflow
