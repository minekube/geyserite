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
| Run               | `cargo run -p geyserite-standalone -- --config config.yml` |
| Test              | `cargo test --workspace` (when actually running tests)     |
| E2E Tests         | See `e2e/CLAUDE.md`                                        |
| Check port status | `cd tools/port-analyzer && bun run extract`                |
| View Java source  | `upstream/GeyserMC/Geyser/`                                |

## Testing Workflow: Replay-Based Equivalence Testing

**Primary testing method: Compare Geyserite packet output against Java Geyser golden file.**

### Overview

Testing has TWO phases:
1. **Recording (once)**: Capture Java Geyser's correct behavior → golden file
2. **Comparison (automated)**: Compare Geyserite output against golden file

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
│                     │  golden.jsonl │  (reference - captures all packets)   │
│                     └───────────────┘                                        │
└──────────────────────────────────────────────────────────────────────────────┘

┌──────────────────────────────────────────────────────────────────────────────┐
│                      PHASE 2: COMPARISON (AUTOMATED)                         │
│                                                                              │
│  Current: Requires user to connect once to create Geyserite capture         │
│  Future: In-process replay with mock client/server (no manual connection)   │
│                                                                              │
│  ┌─────────────────┐     ┌─────────────────┐     ┌─────────────────┐        │
│  │ golden.jsonl    │     │ Geyserite       │     │ Equivalence     │        │
│  │ (Java Geyser)   │────▶│ capture.jsonl   │────▶│ Test            │        │
│  └─────────────────┘     └─────────────────┘     └────────┬────────┘        │
│                                                           │                  │
│                                              ┌────────────▼────────────┐     │
│                                              │ Report: missing packets │     │
│                                              │ extra packets, counts   │     │
│                                              └─────────────────────────┘     │
└──────────────────────────────────────────────────────────────────────────────┘
```

### Step 1: Record Java Geyser Golden File (One-Time)

**Prerequisites:**
- Paper server running on port 25565 (Minecraft 1.21.1)
- Java Geyser JAR built
- Packet capture agent built

```bash
# 1. Build the Java packet capture agent
cd tools/java-packet-agent && ./gradlew build

# 2. Start Paper server
cd minecraft-server && java -jar paper-*.jar --nogui

# 3. Start Java Geyser with capture agent (port 19132)
java -javaagent:tools/java-packet-agent/build/libs/java-packet-agent-1.0-SNAPSHOT.jar \
     -jar upstream/GeyserMC/Geyser/bootstrap/standalone/build/libs/Geyser-Standalone.jar

# 4. Connect with Bedrock client (iOS/Android), complete spawn sequence, disconnect

# 5. Find the capture and copy to golden files
ls captures/java-geyser-raw/  # Find latest session_*.jsonl
cp captures/java-geyser-raw/session_*.jsonl \
   crates/geyserite-test-harness/tests/golden_files/java_geyser_full_session.jsonl
```

### Step 2: Create Geyserite Capture (After Each Fix)

```bash
# 1. Ensure config has packet capture enabled
# config-rust.yml should have:
#   advanced:
#     packet-capture:
#       enabled: true
#       output-dir: "captures/rust-geyserite"

# 2. Start Geyserite with packet capture feature
cargo run -p geyserite-standalone --features packet-capture -- --config config-rust.yml

# 3. Connect with Bedrock client, then disconnect
# Capture is saved to captures/rust-geyserite/session_*.jsonl
```

### Step 3: Run Equivalence Test (Automated)

```bash
cargo test -p geyserite-test-harness --test equivalence_test -- --nocapture
```

**Output shows:**
- Packet count comparison by type
- Missing packets (in golden but not Geyserite)
- Extra packets (in Geyserite but not golden)
- SetLocalPlayerAsInitialized status (spawn success indicator)

### Step 4: Fix Differences

For each missing packet:
1. Search Java Geyser: `grep -r "PacketName" upstream/GeyserMC/Geyser/`
2. Port the translator to Geyserite
3. Create new Geyserite capture (Step 2)
4. Re-run equivalence test (Step 3)

### File Locations

| File | Purpose |
|------|---------|
| `crates/geyserite-test-harness/tests/golden_files/java_geyser_full_session.jsonl` | Reference golden file from Java Geyser |
| `captures/rust-geyserite/session_*.jsonl` | Geyserite captures (latest by timestamp) |
| `captures/golden-recording/merged_golden.jsonl` | Alternative golden location |

### When to Re-Record

**Golden file (rarely):**
- Java Geyser upstream changed significantly
- Golden file corrupted/incomplete
- Protocol version changed

**Geyserite capture (after each fix):**
- After fixing packet translation bugs
- After porting new translators
- After any protocol-related changes

### Future Enhancement: In-Process Replay Testing

**Current limitation:** Geyser uses a global singleton, preventing in-process testing.

**Goal:** Run Geyserite as a library within the test, with mock client/server:
```
Mock Bedrock Client ─(C→P packets)─▶ Geyserite ─(P→S packets)─▶ Mock Java Server
                   ◀─(P→C packets)─           ◀─(S→P packets)─
```

**Required refactoring:**
- Remove `OnceCell<Geyser>` singleton in `geyserite-core/src/geyser.rs`
- Make `Geyser` instantiable for testing
- Test harness creates in-memory connections

This would eliminate the need for manual client connections during testing.

## Current Debug Status

**Goal:** Get Bedrock client joining to work in Geyserite (Rust) like it works in Java Geyser.

**Problem:** iOS client gets stuck on loading screen, never sends `SetLocalPlayerAsInitialized`.

**Method:** Compare Geyserite's packet output against Java Geyser's golden file to find differences.

### Key Differences (from latest equivalence test)

| Packet | Java Geyser | Geyserite | Status |
|--------|-------------|-----------|--------|
| StartGame | 1 | 1 | ✅ |
| SyncEntityProperty | 10 | 0 | ❌ Missing |
| ItemComponent | 1 | 1 | ✅ |
| AvailableEntityIdentifiers | 1 | 1 | ✅ |
| LevelChunk | 1434 | 11 | ⚠️ Low |
| SetLocalPlayerAsInitialized | ✅ | ❌ | Client stuck |

**Priority: Fix missing SyncEntityProperty packets** - These are sent right after StartGame.

### Infrastructure

- **Rust Geyserite:** Port 19132 (`cargo run -p geyserite-standalone -- --config config-rust.yml`)
- **Java Paper Server:** Port 25565 (backend) - **Must be Minecraft 1.21.1**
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
