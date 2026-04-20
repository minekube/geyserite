# Geyserite Development Guide

Rust port of [GeyserMC/Geyser](https://github.com/GeyserMC/Geyser) - a Minecraft Bedrock to Java Edition protocol translator.

## Scope: Standalone Mode Only

**We only port Geyser's Standalone mode.** Do NOT port:

- `bootstrap/spigot/` - Spigot/Paper plugin
- `bootstrap/bungeecord/` - BungeeCord plugin
- `bootstrap/velocity/` - Velocity plugin
- `bootstrap/fabric/` - Fabric mod
- `bootstrap/neoforge/` - NeoForge mod
- `bootstrap/viaproxy/` - ViaProxy integration

**DO port:**

- `core/` - All core protocol translation logic
- `api/` - API types (like `PlatformType`) that core depends on
- `bootstrap/standalone/` - Standalone entry point only

Type definitions that list multiple platforms (e.g., `PlatformType` enum) are fine - they're just data types. What we skip is the actual platform-specific integration code.

## Agent Startup Sequence (CI-Launched)

When you spawn, run this sequence:

### Step 1: Check for new upstream commits (PRIMARY TRIGGER)

```bash
cd upstream/GeyserMC/Geyser && git fetch origin
git log HEAD..origin/master --oneline
```

**If new commits exist:** Follow `upstream/CLAUDE.md` workflow - port those commits first (they define what work matters).

**If no new commits:** Continue to Step 2.

### Step 2: Run port-analyzer

```bash
cd tools/port-analyzer && bun install && bun run extract
```

### Step 3: Pick work

```bash
# High-priority files ready to port (all dependencies met)
jq '.readyToPort | sort_by(-.priority) | .[0:5]' output/dependencies.json

# Or fix existing stubs/TODOs
jq '.stubs | .[0:5]' output/stubs.json
```

### Step 4: Port, test, commit

1. Read the Java source in `upstream/GeyserMC/Geyser/`
2. Port completely - no placeholders
3. `cargo check --workspace` (faster than build, checks compilation)
4. Commit with message: `port: <area> - <what>`

### Step 5: Validate (hard constraint)

```bash
cd tools/port-analyzer && bun run extract --check
```

**This command exits with code 1 if port is incomplete.** Checks:

- Actionable comments (TODOs, placeholders)
- **HIGH severity** stub functions (undocumented `None`/`Default` returns)
- `todo!`/`unimplemented!` macros **without messages**
- Java files still needing port
- Missing "Ported from:" headers

**Note:** LOW/MEDIUM severity stubs don't block CI - they're informational only.

**Success = exit code 0.** The port is complete when all checks pass.

### Rules

- **Port completely** - no placeholders, no "for now we..."
- **Check compilation** - `cargo check --workspace` after changes (faster than build)
- **Never leave worse** - if you can't finish, don't start
- **NEVER delegate to subagents** - do all work yourself, no Task tool with background agents

### No Shortcuts: Port Dependencies When Needed

**CRITICAL: Do not look for "simple" or "minimal" work to avoid demanding ports.**

When porting a file:

❌ **WRONG Approach:**
- "Let me find simple files first"
- "This needs Block base class (368 lines), let me skip it"
- "Let me look for files with minimal dependencies"
- "Let me be pragmatic and avoid infrastructure work"

✅ **RIGHT Approach:**
- Pick the file to port (e.g., WallSkullBlock)
- Does it need SkullBlock? Port SkullBlock first
- Does SkullBlock need Block base class? Port Block base class first
- Port all dependencies completely, then port the target file
- **Hold through demanding work** - that's what complete porting means

**Porting is demanding. That's expected.**

If a file requires 500 lines of infrastructure, you port 500 lines of infrastructure. The alternative is incomplete work, which violates the core principle.

**When given "port 20 files":**
- Commit to porting 20 files properly
- Each file may require porting several dependencies
- That's fine - port the dependencies too
- Don't quit because work is harder than expected
- Don't optimize for "files completed" - optimize for "complete ports"

**Example:** If WallSkullBlock needs:
1. Block base class (368 lines)
2. SkullBlock (85 lines)
3. BlockState methods
4. Property system

Then you port ALL of that before completing WallSkullBlock. That's one properly ported file worth more than 10 incomplete ones.

### Integrity: Always Reference Java, Never Guess

**The upstream Java source is the truth.** Before writing ANY Rust code:

1. Find the Java file in `upstream/GeyserMC/Geyser/`
2. Read and understand the Java implementation
3. Port that logic exactly - don't invent, don't improve, don't guess

**If you're unsure what code should do → read the Java source again.**

### Never Implement from Web Specs

**❌ WRONG:** Reading wiki.vg or minecraft.wiki and implementing from documentation.

**✅ RIGHT:** Finding the actual Java library Geyser uses and porting that code.

If Geyser uses an external library (check `gradle/libs.versions.toml`), that library's source code is the reference - NOT web documentation. Web specs can be outdated, incomplete, or wrong.

**Example:** For Microsoft authentication, Geyser uses `RaphiMC/MinecraftAuth`. Port from `upstream/RaphiMC/MinecraftAuth/`, not wiki.vg specs.

```bash
# Find what libraries Geyser depends on
grep -E "group.*name.*version" upstream/GeyserMC/Geyser/gradle/libs.versions.toml
```

**Critical dependencies are in `upstream/` submodules.** For utility libraries not included (adventure, math), clone if needed.

### Integrity: No Gaming the Analyzer

**If the analyzer flags something incorrectly (false positive):**

- Fix the analyzer logic in `tools/port-analyzer/extract.ts`
- Don't rename/remove comments just to pass

**Never do this:**

```rust
// BAD: Renaming to avoid detection
// was: // TODO: implement this
// now: // Note: needs implementation  ← STILL INCOMPLETE, JUST HIDING IT
```

**Do this instead:**

- If code IS complete but flagged → fix analyzer detection logic
- If code is NOT complete → read Java source, actually complete it
- If blocked → use `todo!("blocked on X")` which is a VALID flag

**Never add `Ported from:` headers to mod.rs files listing Java files that aren't actually implemented in that module - only reference Java files in the specific .rs file that contains their actual Rust implementation.**

### TODO Policy

**TODOs are for blocking dependencies ONLY, not incomplete ports.**

✅ Valid TODO (dependency doesn't exist yet):

```rust
// TODO: Blocked on EntityCache - need session.get_entity_by_java_id()
```

❌ Invalid TODO (incomplete port):

```rust
// TODO: implement this properly
fn translate(...) { /* placeholder */ }
```

**Prefer compiler errors over silent stubs.** If something doesn't exist:

1. **Best:** Don't create it - let callers fail to compile
2. **If must compile:** Use `todo!("blocked on X")` - panics at runtime if called
3. **Never:** Return `None`/`Ok(())`/`Default::default()` **without documentation**

### Understanding Stub Detection

The port-analyzer `stubs.json` flags functions with simple returns for **REVIEW**. Many are actually **correct implementations**.

#### Stub Detection Severity

- **HIGH**: Real stubs needing implementation - `todo!()` without message, unexplained `None`/`Default` returns
- **MEDIUM**: Suspicious but might be correct - simple returns without documentation
- **LOW**: Informational - documented stubs, legacy code, trait defaults

The `--check` mode **only fails on HIGH severity**. LOW/MEDIUM stubs are surfaced for awareness but don't block CI.

#### Documenting Intentional Stubs

If a function intentionally returns a simple value, add a message to `unimplemented!()` or `todo!()`:

```rust
// Instead of (HIGH severity - blocks CI):
unimplemented!()

// Use (LOW severity - informational):
unimplemented!("Export not needed - Geyser only imports packs")
```

Any `unimplemented!()` or `todo!()` with a message is automatically treated as LOW severity.

For simple returns, add a doc comment:

```rust
/// Returns false for water entities. Matches Java: WaterEntity.canBeLeashed()
fn can_be_leashed(&self) -> bool {
    false
}
```

The analyzer recognizes patterns like "matches Java", "intentionally", "by design", "parameter(s) intentionally unused", etc. See `tools/port-analyzer/src/config.ts` for the full list.

#### When to Actually Fix Stubs

Fix stubs when:
- The Java source has real logic that's not ported
- Tests fail because of incorrect return values
- The function is called but returns wrong data

Don't fix stubs when:
- The simple return matches the Java implementation
- It's an architecture compatibility type (Netty→rak-rs)
- It's a trait default that specific types override

**Use dependencies.json** to pick files whose dependencies are already ported:

```bash
# Files where ALL deps (internal Geyser + external upstreams) are ported
jq '.readyToPort | sort_by(-.priority) | .[0:10]' tools/port-analyzer/output/dependencies.json

# See what external upstream deps are blocking the most files
jq '[.allDependencies[].unportedExternalDeps[]] | group_by(.javaPath) | map({file: .[0].javaPath, blocks: length}) | sort_by(-.blocks) | .[0:5]' tools/port-analyzer/output/dependencies.json
```

## Quick Reference

| Task              | Command / Location                                         |
| ----------------- | ---------------------------------------------------------- |
| Check compilation | `cargo check --workspace` (fast, no binary)                |
| Build             | `cargo build --workspace` (slow, creates binary)           |
| Run               | `RUST_LOG=debug cargo run -p geyserite-standalone -- --config config-rust.yml` |
| Test              | `cargo test --workspace` (when actually running tests)     |
| E2E Tests         | See `e2e/CLAUDE.md`                                        |
| Auto-client       | `bash e2e/auto-client/converge.sh --mock` (automated Bedrock test)|
| Check port status | `cd tools/port-analyzer && bun run extract`                |
| View Java source  | `upstream/GeyserMC/Geyser/`                                |

## Testing Workflow: Replay-Based Equivalence Testing

**Primary testing method: Compare Geyserite packet output against Java Geyser golden file.**

### Overview

Testing uses **replay-based equivalence testing**:
1. **Recording (once)**: Capture Java Geyser's correct behavior → golden file
2. **Replay (automated)**: Feed golden file packets to Geyserite, compare output

**We do NOT capture Geyserite** - we replay and compare live output.

```
┌──────────────────────────────────────────────────────────────────────────────┐
│                         PHASE 1: RECORDING (ONE-TIME)                        │
│                                                                              │
│  ┌─────────────┐    ┌───────────────┐    ┌──────────────┐                   │
│  │ iOS Client  │───▶│  Java Geyser  │───▶│ Paper Server │                   │
│  │ (manual)    │    │  + capture    │    │              │                   │
│  └─────────────┘    └───────┬───────┘    └──────────────┘                   │
│                             │                                                │
│                     ┌───────▼───────┐                                        │
│                     │  golden.jsonl │  (captures all 4 directions)          │
│                     │  C→P, P→C,    │                                        │
│                     │  P→S, S→P     │                                        │
│                     └───────────────┘                                        │
└──────────────────────────────────────────────────────────────────────────────┘

┌──────────────────────────────────────────────────────────────────────────────┐
│                      PHASE 2: REPLAY TESTING (AUTOMATED)                     │
│                                                                              │
│  ┌─────────────────┐                                                         │
│  │  golden.jsonl   │                                                         │
│  │  (Java Geyser)  │                                                         │
│  └────────┬────────┘                                                         │
│           │                                                                  │
│   ┌───────▼───────┐    ┌─────────────┐    ┌───────────────┐                 │
│   │ Mock Bedrock  │───▶│  Geyserite  │───▶│ Mock Java     │                 │
│   │ Client        │    │  (under     │    │ Server        │                 │
│   │ (sends C→P)   │◀───│   test)     │◀───│ (sends S→P)   │                 │
│   └───────────────┘    └─────────────┘    └───────────────┘                 │
│           │ receives P→C                         │ receives P→S             │
│           ▼                                      ▼                           │
│   ┌─────────────────────────────────────────────────────────────┐           │
│   │ Compare Geyserite output vs golden file expected output     │           │
│   │ - P→C packets should match golden's P→C                     │           │
│   │ - P→S packets should match golden's P→S                     │           │
│   └─────────────────────────────────────────────────────────────┘           │
└──────────────────────────────────────────────────────────────────────────────┘
```

### Step 1: Record Java Geyser Golden File (One-Time)

**Prerequisites:**
- Paper server running on port 25565 (version must match Java Geyser's supported version)
- Paper server must have `online-mode=false` in `server.properties`
- Java Geyser JAR built
- Packet capture agent built

**CRITICAL: Use offline authentication for testing:**
- `config-java-geyser.yml`: `auth-type: offline`
- Paper `server.properties`: `online-mode=false`

This avoids Xbox/Microsoft authentication which complicates testing.

```bash
# 1. Start Paper server (ensure online-mode=false in server.properties)
cd minecraft-server && java -jar paper*.jar --nogui

# 2. Start Java Geyser with capture agent (uses config-java-geyser.yml)
java -javaagent:upstream/java-instrumentation/build/libs/geyser-packet-capture-1.0.0.jar=captures/java-geyser-raw \
     -jar upstream/GeyserMC/Geyser/bootstrap/standalone/build/libs/Geyser-Standalone.jar \
     -c config-java-geyser.yml

# 3. Connect with Bedrock client (iOS/Android), complete spawn sequence, disconnect
# 4. Stop Java Geyser (Ctrl+C)
```

### Step 1b: Merge Capture Files

The Java agent creates separate files per session type that need to be merged.
The agent extracts packet IDs from Geyser's codec dynamically via `codec.getPacketDefinition(class).getId()`.

```bash
# The agent creates separate files:
# - bedrock_session_*.jsonl  (P→C packets)
# - java_session_*.jsonl     (C→P, P→S, S→P packets)

# Find the latest capture files
ls -lt captures/java-geyser-raw/*.jsonl | head -5

# Merge files (the fix script also validates packet IDs as a fallback)
python3 tools/fix_golden_capture.py \
    captures/java-geyser-raw/bedrock_session_*_YYYYMMDD_HHMMSS.jsonl \
    captures/java-geyser-raw/java_session_*_YYYYMMDD_HHMMSS.jsonl \
    > crates/geyserite-test-harness/tests/golden_files/java_geyser_full_session.jsonl

# Verify the golden file has all 4 directions
cat crates/geyserite-test-harness/tests/golden_files/java_geyser_full_session.jsonl | jq -r '.dir' | sort | uniq -c
# Should show: C→P, P→C, P→S, S→P
```

**How packet IDs work:**
- Agent calls `BedrockCodec.getPacketDefinition(packet.getClass()).getId()` for correct IDs
- If codec lookup fails (shouldn't happen), falls back to `className.hashCode()` → wrong IDs
- The fix script maps packet names → correct IDs as a safety net
- Captures are split across files, must merge for all 4 directions

### Step 2: Run Equivalence Test (Automated - No Manual Connection)

```bash
# Validate golden file structure
cargo test -p geyserite-test-harness --test equivalence_test -- test_golden_file_completeness --nocapture

# Run full replay test (requires Geyserite binary)
cargo test -p geyserite-test-harness --test equivalence_test -- test_replay_equivalence --nocapture --ignored
```

**The test automatically:**
1. Starts Geyserite
2. Starts mock Java server (responds with S→P packets from golden)
3. Connects mock Bedrock client
4. Sends C→P packets from golden to Geyserite
5. Compares Geyserite's P→C output against golden's P→C

### Step 3: Fix Differences

For each missing/wrong packet:
1. Search Java Geyser: `grep -r "PacketName" upstream/GeyserMC/Geyser/`
2. Port the translator to Geyserite
3. Re-run equivalence test (fully automated, no manual capture needed)

### File Locations

| File | Purpose |
|------|---------|
| `crates/geyserite-test-harness/tests/golden_files/java_geyser_full_session.jsonl` | Reference golden file from Java Geyser |

### When to Re-Record Golden File

The golden file only needs re-recording when:
- Java Geyser upstream changed significantly
- Golden file corrupted/incomplete (missing SetLocalPlayerAsInitialized)
- Bedrock protocol version changed (client update)
- Minecraft version changed

**Note:** `handler.rs::packet_name()` is only for debug logging - it does NOT affect test results.
Tests compare by packet ID, not packet name.

**Required refactoring:**
- Remove `OnceCell<Geyser>` singleton in `geyserite-core/src/geyser.rs`
- Make `Geyser` instantiable for testing
- Test harness creates in-memory connections

This would eliminate the need for manual client connections during testing.

## Automated Convergence Loop (No Human Needed)

**Primary method for fixing Bedrock client join issues.** Uses a programmatic Bedrock client (PrismarineJS `bedrock-protocol`) instead of a real iOS/Android device.

### Setup (one-time)

```bash
cd e2e/auto-client && npm install
```

### The Loop

Run the convergence script — it auto-starts a mock/real Java server, starts Geyserite, connects the programmatic client, and prints a structured diagnosis:

```bash
# Recommended: mock Java server via npm (no Paper, no Docker, no Java server needed)
bash e2e/auto-client/converge.sh --mock

# Alternative: auto-downloads and starts Paper (needs Java 21+)
bash e2e/auto-client/converge.sh --paper

# Alternative: use Docker Compose to manage Paper
bash e2e/auto-client/converge.sh --docker

# Or if Paper is already running on port 25565
bash e2e/auto-client/converge.sh
```

The `--mock` flag uses PrismarineJS `minecraft-protocol` to create a mock Java Edition server entirely in Node.js. No Paper JAR, no Docker, no Java server needed — just `npm install`. The mock server handles the full Java protocol handshake and sends enough data for the Bedrock client to complete the login sequence.

The `--paper` flag downloads Paper via PaperMC API and runs it natively (requires Java 21+). The Paper server persists across runs in `.paper-server/` — only Geyserite restarts each iteration.

**Exit codes:**
- `0` = SUCCESS (client fully joined)
- `1` = BUILD_FAIL (fix compilation errors)
- `2` = NEEDS_FIX (diagnosis printed — fix the identified packet handler)
- `3` = SETUP_ERROR (Java not found, missing deps)

### Agent Workflow

1. Run `bash e2e/auto-client/converge.sh --mock`
2. Read the DIAGNOSIS output — it tells you exactly where the connection failed
3. The diagnosis gives you:
   - `lastPacket`: The last P→C packet the client received before failure
   - `error`: The specific error message (malformed packet, missing field, etc.)
   - `problem`: What's likely wrong
   - `fixLocation`: Where to look in the codebase
4. Find the next expected packet after `lastPacket` in Java Geyser's login flow
5. Fix that packet's translator/handler in Geyserite
6. `cargo check --workspace` to verify compilation
7. Run `converge.sh` again — the client should get ONE PACKET FURTHER
8. Repeat until exit code 0

### Mapping Diagnosis to Fix

| Last Packet | Likely Problem | Where to Fix |
|---|---|---|
| (none) | RakNet/connection level failure | `bedrock-protocol-rs/` connection handling |
| `network_settings` | Encryption handshake broken | `LoginEncryptionUtils` port, session crypto |
| `server_to_client_handshake` | Client can't complete handshake | JWT/encryption key generation |
| `resource_packs_info` | Resource pack response handling | `ResourcePackPacketHandler` |
| `resource_pack_stack` | Missing StartGame | `JavaLoginTranslator` / `StartGame` construction |
| `start_game` | Missing post-StartGame packets | `BiomeDefinitionList`, `CreativeContent`, `AvailableEntityIdentifiers` |
| `creative_content` | Missing PlayStatus(PlayerSpawn) | Session state machine not advancing |
| `play_status` (login_success) | Stuck before resource packs | Resource pack negotiation |
| `play_status` (player_spawn) | SUCCESS — client should init | This means it's working |

**Critical: each iteration should advance by at least one packet.** If two consecutive runs show the same `lastPacket`, re-read the Java source for the packet AFTER `lastPacket`.

### Reference: Java Geyser Login Sequence

- `upstream/GeyserMC/Geyser/core/src/main/java/org/geysermc/geyser/session/UpstreamPacketHandler.java`
- `upstream/GeyserMC/Geyser/core/src/main/java/org/geysermc/geyser/util/LoginEncryptionUtils.java`

### Why This Converges

The Bedrock login sequence is linear — ~15-20 packets in a fixed order. Each iteration, the programmatic client reports exactly which packet it got stuck on. Fix that one packet, and the next iteration gets one step further. After 15-20 successful fixes, the client joins.

Key properties:
- **No human needed** — no iOS device, no manual connection
- **Specific errors** — which packet, what's wrong with it
- **Monotonic progress** — packet count increases each iteration
- **Trustworthy client** — `bedrock-protocol` is battle-tested (powers Prismarine bots)

### Files

| File | Purpose |
|---|---|
| `e2e/auto-client/connect.ts` | Programmatic Bedrock client |
| `e2e/auto-client/converge.sh` | Convergence loop script |
| `e2e/auto-client/mock-java-server.ts` | Mock Java server (npm-only, replaces Paper) |
| `e2e/auto-client/paper-server.ts` | Paper server manager (download + run) |
| `e2e/auto-client/packets.log` | Packet log from last run (gitignored) |
| `e2e/auto-client/result.json` | Structured result from last run (gitignored) |
| `e2e/auto-client/geyserite-stderr.log` | Geyserite logs from last run (gitignored) |

## Current Debug Status

**Goal:** Get Bedrock client joining to work in Geyserite (Rust) like it works in Java Geyser.

**Problem:** iOS client gets stuck on loading screen, never sends `SetLocalPlayerAsInitialized`.

**Method:** Compare Geyserite's packet output against Java Geyser's golden file to find differences.

### Golden File Status

**BLOCKER: Golden file needs re-recording with fixed Java capture agent.**

The current golden file has **toString() text** instead of binary protocol data for:
- **C→P (Bedrock client→proxy):** 318/320 packets have text format
- **P→S (Java proxy→server):** 98/406 packets have text format

The Java capture agent has been **fixed** - see `upstream/java-instrumentation/`:
- `BedrockIngressInterceptor.java` - Fixed C→P serialization
- `JavaPacketInterceptor.java` - Fixed P→S serialization

**To re-record the golden file:**
```bash
# 1. Start Paper server with online-mode=false
cd minecraft-server && java -jar paper*.jar --nogui

# 2. Start Java Geyser with capture agent (uses config-java-geyser.yml)
java -javaagent:upstream/java-instrumentation/build/libs/geyser-packet-capture-1.0.0.jar=captures/java-geyser-raw \
     -jar upstream/GeyserMC/Geyser/bootstrap/standalone/build/libs/Geyser-Standalone.jar \
     -c config-java-geyser.yml

# 3. Connect with real Bedrock client (iOS/Android), complete spawn sequence, disconnect

# 4. Merge capture files into golden file
python3 tools/fix_golden_capture.py \
    captures/java-geyser-raw/bedrock_session_*.jsonl \
    captures/java-geyser-raw/java_session_*.jsonl \
    > crates/geyserite-test-harness/tests/golden_files/java_geyser_full_session.jsonl

# 5. Verify golden file format
cargo test -p geyserite-test-harness -- test_golden_file_binary_data_format --nocapture
```

### Working Tests

These tests work **without** the golden file re-recording:

```bash
# Validates golden file structure (passes - file exists and has data)
cargo test -p geyserite-test-harness -- test_golden_file_completeness --nocapture

# Validates data format (passes informational, shows what needs fixing)
cargo test -p geyserite-test-harness -- test_golden_file_binary_data_format --nocapture

# Programmatic test - sends real binary packets (PASSES - confirms Geyserite works)
cargo test -p geyserite-test-harness -- test_programmatic_network_settings --ignored --nocapture
```

The **programmatic test proves Geyserite's basic packet handling works** - it sends a proper RequestNetworkSettings packet and receives NetworkSettings response.

### Infrastructure

- **Rust Geyserite:** Port 19132 (`cargo run -p geyserite-standalone -- --config config-rust.yml`)
- **Java Paper Server:** Port 25565 (backend) - version must match Java Geyser's supported version
- **Golden file:** `crates/geyserite-test-harness/tests/golden_files/java_geyser_full_session.jsonl`

**IMPORTANT: Always use `auth-type: offline`** - No Xbox/Microsoft authentication for testing.

### Packet Captures

- Geyserite captures: `captures/session_*.jsonl` (latest by modification time)
- Java golden file: `crates/geyserite-test-harness/tests/golden_files/java_geyser_full_session.jsonl`
- Recording instructions: See `golden_files/README.md`

## Subsystem Documentation

| Directory                         | CLAUDE.md                                                                            | Purpose                                  |
| --------------------------------- | ------------------------------------------------------------------------------------ | ---------------------------------------- |
| `upstream/`                       | [upstream/CLAUDE.md](upstream/CLAUDE.md)                                             | Java source submodules & sync workflow   |
| `tools/port-analyzer/`            | [tools/port-analyzer/CLAUDE.md](tools/port-analyzer/CLAUDE.md)                       | Porting intelligence & progress tracking |
| `e2e/`                            | [e2e/CLAUDE.md](e2e/CLAUDE.md)                                                       | End-to-end integration tests             |
| `crates/bedrock-protocol-rs/`     | [crates/bedrock-protocol-rs/CLAUDE.md](crates/bedrock-protocol-rs/CLAUDE.md)         | Bedrock protocol implementation          |
| `crates/geyserite-protocol-java/` | [crates/geyserite-protocol-java/CLAUDE.md](crates/geyserite-protocol-java/CLAUDE.md) | Java Edition protocol                    |

**Load these docs as needed.** Don't load everything upfront - read the relevant subsystem doc when working in that area.

## Critical Rules

### 1. Always Reference Java Geyser First

**Before implementing ANY feature, read the Java source in `upstream/GeyserMC/Geyser/`.**

```bash
# Find Java files
find upstream/GeyserMC/Geyser -name "*.java" | grep -i <name>

# Search for patterns
grep -r "pattern" upstream/GeyserMC/Geyser/core/src/main/java/
```

### 2. No Placeholder Code

**DO NOT write:**

- "In a full implementation, we would..."
- "For now, we just..."
- "// skip for now"
- Underscore-prefixed args that ignore ported logic

**Instead:** Port the Java code correctly. If blocked, use a single clear `// TODO: <specific blocker>`.

### 3. File Headers Required

Every ported file needs:

```rust
//! Short description of the module
//!
//! Ported from: org/geysermc/geyser/path/to/File.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/path/to/File.java
```

### 4. Run Port Analyzer

Before starting work, get current porting state:

```bash
cd tools/port-analyzer
bun install && bun run extract
jq '.readyToPort | sort_by(-.priority) | .[0:10]' output/dependencies.json
```

### 5. E2E Test After Major Changes

After significant porting work, verify it actually works:

```bash
cd e2e && bun test
```

See `e2e/CLAUDE.md` for full setup.

## Packet Replay Testing (Behavioral Equivalence)

### Philosophy

The goal is **behavioral equivalence**: Geyserite must produce identical packet output to Java Geyser for the same inputs. We achieve this through:

1. **Golden File Recording** - Capture a complete session from Java Geyser (the reference implementation)
2. **Validation Test** - Verify the golden file still works with Java Geyser (catches protocol updates)
3. **Equivalence Test** - Run the same inputs through Geyserite and compare outputs

### Test Architecture

```
┌─────────────────────────────────────────────────────────────────────────┐
│                    RECORDING PHASE (manual, one-time)                   │
│                                                                         │
│  ┌──────────────┐    ┌───────────────┐    ┌──────────────┐             │
│  │ Real Bedrock │───▶│  Java Geyser  │───▶│ Paper Server │             │
│  │ Client (iOS) │◀───│  (instrumented)│◀───│              │             │
│  └──────────────┘    └───────┬───────┘    └──────────────┘             │
│                              │                                          │
│                      ┌───────▼───────┐                                  │
│                      │ golden.jsonl  │  All 4 directions:              │
│                      │               │  C→P, P→C, P→S, S→P             │
│                      └───────────────┘                                  │
└─────────────────────────────────────────────────────────────────────────┘

┌─────────────────────────────────────────────────────────────────────────┐
│                    VALIDATION PHASE (CI)                                │
│                                                                         │
│  Test: "Does Java Geyser still work with our golden file?"             │
│  Purpose: Detect Geyser protocol changes requiring re-recording        │
│                                                                         │
│  ┌─────────────────┐     ┌───────────────┐     ┌──────────────┐        │
│  │ golden.jsonl    │────▶│  Java Geyser  │────▶│ Paper Server │        │
│  │ (C→P as input)  │     │  (live)       │     │              │        │
│  └─────────────────┘     └───────┬───────┘     └──────────────┘        │
│                                  │                                      │
│                          ┌───────▼───────┐                              │
│                          │ COMPARE P→C   │ ◀── If different,           │
│                          │ with golden   │     Geyser changed,         │
│                          └───────────────┘     need new recording      │
└─────────────────────────────────────────────────────────────────────────┘

┌─────────────────────────────────────────────────────────────────────────┐
│                    EQUIVALENCE PHASE (CI)                               │
│                                                                         │
│  Test: "Does Geyserite produce identical output to Java Geyser?"       │
│                                                                         │
│  ┌─────────────────┐     ┌───────────────┐     ┌──────────────┐        │
│  │ golden.jsonl    │     │   Geyserite   │     │ Mock Java    │        │
│  │                 │     │  (under test) │     │ Server       │        │
│  │ C→P packets ────┼────▶│               │────▶│ (responds    │        │
│  │ S→P packets ────┼────▶│               │◀────│  with S→P)   │        │
│  └─────────────────┘     └───────┬───────┘     └──────────────┘        │
│                                  │                                      │
│                          ┌───────▼───────┐                              │
│                          │ COMPARE P→C   │  Same inputs (C→P, S→P)     │
│                          │ COMPARE P→S   │  must produce same outputs  │
│                          │ with golden   │  (P→C, P→S)                 │
│                          └───────────────┘                              │
│                                                                         │
│  PASS = Geyserite behaves identically to Java Geyser                   │
│  FAIL = Geyserite diverges - fix the Rust port                         │
└─────────────────────────────────────────────────────────────────────────┘
```

### Commands

```bash
# Run all packet replay tests
cargo test -p geyserite-test-harness

# Re-record golden files (requires Paper server + Java Geyser)
cargo test -p geyserite-test-harness --features record-golden -- --ignored

# Validate golden file still works with Java Geyser
cargo test -p geyserite-test-harness -- test_validate_golden_with_java_geyser

# Test Geyserite equivalence
cargo test -p geyserite-test-harness -- test_geyserite_equivalence
```

### Golden File Location

```
crates/geyserite-test-harness/tests/golden_files/
├── java_geyser_full_session.jsonl   # Complete login → spawn session
└── README.md                         # Recording instructions
```

### When to Re-record

Re-record golden files when:
1. **Validation test fails** - Java Geyser changed protocol
2. **Upstream Geyser updates** - After bumping `upstream/GeyserMC/Geyser`
3. **Protocol version changes** - New Minecraft/Bedrock version

### Recording Setup

The test harness handles recording automatically:

1. Starts Java Geyser with instrumentation agent
2. Starts Paper server
3. Runs mock Bedrock client through full login sequence
4. Captures all packets to golden file
5. Cleans up processes

No manual file copying required.

### Packet Capture Format (JSONL)

```json
{"ts":26549,"dir":"C→P","proto":"Bedrock","id":193,"name":"RequestNetworkSettings","state":"Login","size":4,"data":[...]}
{"ts":30881,"dir":"P→C","proto":"Bedrock","id":7225,"name":"NetworkSettingsPacket","state":"Login","size":10,"data":[...]}
```

Fields:
- `ts` - Timestamp in microseconds since session start
- `dir` - Direction: `C→P`, `P→C`, `P→S`, `S→P`
- `proto` - Protocol: `Bedrock` or `Java`
- `id` - Packet ID
- `name` - Human-readable packet name
- `state` - Session state when captured
- `size` - Packet size in bytes
- `data` - Raw packet bytes (base64 or JSON array)

### Comparison Rules

Since we replay the exact same captured session, outputs should match exactly:

| Aspect | Comparison |
|--------|------------|
| Packet presence | All packets must appear |
| Packet order | Must match exactly |
| Packet content | Must match exactly (same inputs = same outputs) |
| Timing | Not compared (replay is deterministic) |

See `crates/geyserite-test-harness/src/comparator.rs` for comparison logic.

## Project Structure

```
geyserite/
├── crates/
│   ├── geyserite-api/           # Public API traits
│   ├── geyserite-core/          # Core implementation
│   │   └── src/
│   │       ├── session/         # Session management
│   │       ├── translator/      # Packet translators
│   │       │   ├── protocol/bedrock/  # Bedrock→Java
│   │       │   ├── protocol/java/     # Java→Bedrock
│   │       │   └── inventory/         # Inventory translation
│   │       ├── entity/          # Entity system
│   │       ├── registry/        # Protocol registries
│   │       └── ...
│   ├── geyserite-standalone/    # CLI entry point
│   ├── geyserite-protocol-java/ # Java Edition protocol
│   ├── bedrock-protocol-rs/     # Bedrock protocol (CloudburstMC port)
│   └── bedrock/                 # Legacy bedrock-rs fork (being replaced)
├── upstream/                    # Java source submodules (READ-ONLY)
│   ├── GeyserMC/Geyser/         # Main Geyser source
│   ├── CloudburstMC/Protocol/   # Bedrock protocol reference
│   ├── GeyserMC/MCProtocolLib/  # Java protocol reference
│   └── GeyserMC/mappings/       # Block/item mappings
├── tools/
│   └── port-analyzer/           # Porting progress tool
├── e2e/                         # End-to-end tests
└── resources/                   # Mappings, languages
```

## Porting Workflow

### Starting a Porting Session

1. **Check upstream for new commits** (see `upstream/CLAUDE.md`)
2. **Run port analyzer** to see current state
3. **Pick a file to port** from `dependencies.json` (prioritize high-impact)
   - **Do not filter for "simple" or "easy" files**
   - High-priority files are high-priority for a reason
   - If dependencies are needed, port them too
4. **Read the Java source** in `upstream/GeyserMC/Geyser/`
5. **Port all dependencies first** if the file needs them
6. **Implement in Rust** following patterns below
7. **Check** with `cargo check --workspace` (fast compilation check)
8. **Commit** with proper message format

### Commit Message Format

```
port: <area> - <what was ported>

Ported from: GeyserMC/Geyser@<commit-sha>
- <specific changes>
```

### Translator Porting Pattern

```rust
//! Translates Java Foo packets to Bedrock
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaFooTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaFooTranslator.java

use crate::session::GeyserSession;
use geyserite_protocol_java::packet::FooPacket;
use bedrockrs_proto::packets::BarPacket;

pub struct JavaFooTranslator;

impl JavaFooTranslator {
    pub fn translate(session: &mut GeyserSession, packet: &FooPacket) {
        // Port Java logic here - reference the upstream source
        let bedrock_packet = BarPacket {
            // Map fields from Java packet
        };
        session.send_upstream_packet(bedrock_packet);
    }
}
```

## Porting Guidelines

### Core Principles

1. **Match existing patterns** - Look at similar ported code in the codebase first
2. **Preserve Java logic** - Don't simplify or "improve" - port exactly what Java does
3. **Handle all cases** - If Java checks for null, you check for `Option::None`
4. **No invented behavior** - If unsure, read the Java source again

### What to Look For in Existing Code

Before porting, find similar already-ported code:

```bash
# Find similar translators
ls crates/geyserite-core/src/translator/protocol/java/

# See how session is used
grep -r "session\." crates/geyserite-core/src/

# Find type mappings
grep -r "struct.*Packet" crates/
```

### Key Mappings (Learn from Codebase)

- Java `@Nullable` → Rust `Option<T>`
- Java collections → Rust `Vec`, `HashMap`, `HashSet`
- Java `synchronized` → Rust `Mutex` or `RwLock`
- Java exceptions → Rust `Result` or early return with logging
- Java `CompletableFuture` → Rust `async`/`tokio::spawn`

**See existing code for exact patterns used in this project.**

### Don't Do

- Invent logic not in the Java source
- Skip null checks / edge cases Java handles
- Write placeholder implementations
- Guess at behavior without reading Java source

## Key Abstractions

| Java                       | Rust                    | Notes                  |
| -------------------------- | ----------------------- | ---------------------- |
| `GeyserSession`            | `GeyserSession`         | Core session state     |
| `SessionData`              | `GeyserSession` fields  | Merged into session    |
| `PacketTranslator<T>`      | `impl Translator` trait | Per-packet translators |
| `Registry`                 | `Registry<T>`           | Protocol registries    |
| `BedrockData` / `JavaData` | `SessionCache` variants | Per-protocol caches    |

## Protocol Libraries

| Protocol | Java Library          | Rust Port                  |
| -------- | --------------------- | -------------------------- |
| Bedrock  | CloudburstMC/Protocol | `bedrock-protocol-rs/`     |
| Java     | MCProtocolLib         | `geyserite-protocol-java/` |

See the respective `CLAUDE.md` files for serialization patterns.

## Common Issues

### "Can't find Java source"

```bash
# Make sure submodules are initialized
git submodule update --init --recursive
```

### "E2E tests fail to start"

```bash
cd e2e
bun run docker:up  # Start Paper server first
```

## Resources

- [GeyserMC Wiki](https://wiki.geysermc.org/)
- [Bedrock Protocol Docs](https://wiki.vg/Bedrock_Protocol)
- [Java Protocol Wiki](https://wiki.vg/Protocol)
