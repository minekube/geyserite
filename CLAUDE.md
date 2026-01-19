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
