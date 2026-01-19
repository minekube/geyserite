# Port Analyzer - Agent Guide

This tool provides **porting intelligence** for the Geyserite project. Use it to understand the current state of the Java → Rust port and find work to do.

## When to Run

**Run this tool FIRST when starting porting work.** It gives you current state:

```bash
cd tools/port-analyzer
bun install   # first time only
bun run extract
```

**Run again after making porting progress** to verify and update state.

## CI Validation Mode

Use `--check` to validate port completeness (exits with code 1 if incomplete):

```bash
bun run extract --check
```

This checks:

- ❌ Actionable comments (TODOs, placeholders, incomplete markers)
- ❌ **HIGH severity** stub functions (undocumented `None`/`Default::default()` returns)
- ❌ `todo!`/`unimplemented!` macros **without messages**
- ❌ Java files still needing port
- ❌ Rust files missing "Ported from:" headers

**Note:** LOW/MEDIUM severity stubs don't block CI - they're informational only.

**Exit code 0 = port complete. Exit code 1 = work remaining.**

## Output is Committed to VCS

The `output/` directory is committed as a **checkpoint**:

- Shows "last known state" from previous porting session
- Provides quick reference without running the tool
- **Always re-run for fresh data** when doing porting work

After porting, commit the updated output:

```bash
git add tools/port-analyzer/output/
git commit -m "port-analyzer: update porting status"
```

## Quick Start

This generates reports in `output/`:

- `actionable.json` - TODOs, placeholders, skips, incomplete markers
- `porting.json` - Missing headers, unimplemented macros, translator status
- `dependencies.json` - Dependency graph for prioritizing work
- `stubs.json` - Functions with empty/placeholder implementations

## Exclusions from Ready-to-Port

Some files are automatically excluded from the `readyToPort` list even if their dependencies are satisfied:

**Platform-specific:**
- `GeyserLogger.java` - Logger interface implemented per-platform (standalone has its own)

**Configurate-specific (Rust uses serde_yaml):**
- `ConfigLoader.java` - Java configurate loader
- `ConfigMigrations.java` - Java configurate migration system
- `ConfigurationCommentMover.java` - Java configurate comment preservation
- `ExcludePlatform.java` - Annotation processor for platform-specific config
- `GeyserPluginConfig.java` - Plugin platform config (not standalone)
- `GeyserRemoteConfig.java` - Remote config interface (Rust uses unified GeyserConfig)
- `LowercaseEnumSerializer.java` - Java configurate serializer
- `PluginSpecific.java` - Annotation for plugin-specific config

**Command framework:**
- `*/command/defaults/*Command.java` - Command implementations require command framework
- `*/command/*Command.java` - Any command file in command package
- `*/extension/command/*` - Extension command infrastructure
- `*CommandManager.java` - Command manager infrastructure

**Netty-specific infrastructure (Rust uses tokio + rak-rs):**
- `*/netty/handler/Rak*.java` - RakNet channel handlers (rak-rs handles internally)
- `*/netty/Bootstraps.java` - Netty bootstrap configuration
- `*/netty/*ChannelWrapper*.java` - Netty channel wrappers
- `*/netty/DefaultChannelPipelinePublic.java` - Netty pipeline utility
- `*/netty/GeyserInjector.java` - Plugin injector (plugin platforms only)
- `*/netty/IoHandlerWrapper.java` - Netty IO handler
- `*/netty/LocalSession.java` - Local server session (plugin mode)

**Why pattern-based exclusions?**
New files matching these patterns will be automatically excluded without needing code changes. To add new exclusions, edit `EXCLUDED_FROM_READY_TO_PORT_PATTERNS` in `extract.ts`.

## Finding Work

### Get highest-priority files to port

Files that many other files depend on - porting these unblocks more work:

```bash
jq '.readyToPort | sort_by(-.priority) | .[0:10]' output/dependencies.json
```

### Get files with no dependencies (easiest to port)

```bash
jq '.readyToPort | map(select(.importedBy | length == 0))' output/dependencies.json
```

### Get blocked files and what they're waiting on

```bash
jq '.blocked | .[0:10]' output/dependencies.json
```

### External upstream dependencies (shown automatically in CLI)

The CLI output already shows the **top 5 blocking external deps**:

```
🚧 Top blocking external deps (port these to unblock more work):
   • NbtMap (CloudburstMC/Protocol) → bedrock/nbtx — blocks 31 files
   • DataComponents (GeyserMC/MCProtocolLib) → geyserite-protocol-java — blocks 28 files
   ...
```

For deeper exploration, use jq:

```bash
# Files blocked by external deps
jq '.allDependencies[] | select(.unportedExternalDeps | length > 0) | {javaFile, unportedExternalDeps}' output/dependencies.json | head -50

# Full list of blocking external deps (CLI shows top 5)
jq '[.allDependencies[].unportedExternalDeps[]] | group_by(.javaPath) | map({file: .[0].javaPath, upstream: .[0].upstream, rustCrate: .[0].rustCrate, blocksFiles: length}) | sort_by(-.blocksFiles) | .[0:10]' output/dependencies.json
```

### Get missing translators

```bash
jq '.translators | map(select(.ported == false))' output/porting.json
```

### Get high-severity actionable items

```bash
jq '.items | map(select(.severity == "high"))' output/actionable.json
```

### Get stub functions needing real implementation

```bash
jq '.stubs | map(select(.severity == "high"))' output/stubs.json
```

## Understanding the Output

### dependencies.json

| Field                  | Meaning                                                                                |
| ---------------------- | -------------------------------------------------------------------------------------- |
| `readyToPort`          | Files where ALL dependencies (internal + external) are ported                          |
| `blocked`              | Files waiting on unported dependencies                                                 |
| `priority`             | Number of files that import this one (higher = more impact)                            |
| `unportedDeps`         | Internal Geyser dependencies blocking this file                                        |
| `unportedExternalDeps` | External upstream deps blocking this file (CloudburstMC, MCProtocolLib, MinecraftAuth) |
| `externalImports`      | All external imports with porting status                                               |

**External dependencies are tracked from:**

- `org.cloudburstmc.*` → `crates/bedrock-protocol-rs/` or `crates/bedrock/nbtx/`
- `org.geysermc.mcprotocollib.*` → `crates/geyserite-protocol-java/`
- `net.raphimc.minecraftauth.*` → `crates/geyserite-core/src/auth/`

A file is only `readyToPort: true` when **both** internal Geyser deps **and** external upstream deps are ported.

### porting.json

| Field              | Meaning                                             |
| ------------------ | --------------------------------------------------- |
| `missingHeaders`   | Rust files without `//! Ported from:` header        |
| `macroCalls`       | `unimplemented!()`, `todo!()`, `panic!("not impl")` |
| `translators`      | Java → Rust translator comparison                   |
| `javaFileCoverage` | Which Java files have Rust ports                    |

### actionable.json

| Severity  | Meaning                                                          |
| --------- | ---------------------------------------------------------------- |
| 🔴 high   | `TODO`, `FIXME`, "In a full implementation...", "For now, we..." |
| 🟡 medium | "skip for now", "placeholder", "stub", `_unused` args            |
| 🟢 low    | `NOTE`, `WARNING`, `XXX`                                         |

### stubs.json

| Stub Type             | Meaning                                                  |
| --------------------- | -------------------------------------------------------- |
| `empty`               | Function body is empty                                   |
| `default_return`      | Returns `None`, `Ok(())`, `Default::default()`, etc.     |
| `panic_unimplemented` | Body is just `panic!()` / `todo!()` / `unimplemented!()` |

| Severity | Meaning                                                                    |
| -------- | -------------------------------------------------------------------------- |
| 🔴 high  | Real stubs needing implementation - `todo!()` without message, undocumented returns |
| 🟡 medium | Suspicious but might be correct - simple returns without documentation    |
| 🟢 low   | Informational - documented stubs, `todo!("message")`, trait defaults      |

## Understanding Stub Detection

**IMPORTANT:** The stub detector flags functions with simple returns for REVIEW, not automatic fixing. Many flagged functions are **correct implementations**.

### Stub Detection Severity

The `--check` mode **only fails on HIGH severity**. LOW/MEDIUM stubs are informational.

- **HIGH**: Real stubs - `todo!()` without message, unexplained `None`/`Default` returns
- **MEDIUM**: Suspicious but might be correct - simple returns without documentation
- **LOW**: Documented stubs - `todo!("reason")`, `unimplemented!("reason")`, trait defaults

### Documenting Intentional Stubs

If a function intentionally returns a simple value, add a message to `unimplemented!()` or `todo!()`:

```rust
// Instead of (HIGH severity - blocks CI):
unimplemented!()

// Use (LOW severity - informational):
unimplemented!("Export not needed - Geyser only imports packs")
```

Any `unimplemented!()` or `todo!()` with a message is automatically treated as LOW severity.

### When Simple Returns Are CORRECT

1. **Trait default implementations** - `Entity::is_living_entity() → false` is correct for the base trait
2. **Signal-only packets** - Packets with no data fields have empty `serialize()`
3. **Architecture compatibility** - Netty types return empty/None because rak-rs handles the real work
4. **Type-specific returns** - `WaterEntity::can_be_leashed() → false` matches Java exactly
5. **Console/logger types** - `ConsoleLogger::player_uuid() → None` is correct (console has no player)

### How to Mark Functions as Verified

Add doc comments that explain why the simple return is correct:

```rust
/// Returns false because water entities cannot be leashed.
/// Matches Java: WaterEntity.canBeLeashed() returns false.
fn can_be_leashed(&self) -> bool {
    false
}

/// Parameters intentionally unused - rak-rs handles ping responses internally.
fn handle_ping(&self, _ctx: &Context, _msg: &Ping) {
    // Netty-style handling replaced by rak-rs
}
```

### Patterns the Analyzer Recognizes

The analyzer skips functions with doc comments containing:
- "intentionally", "by design", "matches Java"
- "parameter(s) intentionally unused"
- "default implementation", "subclasses override"
- "compatibility stub", "replaced by rak-rs"
- "console has no", "no session/connection/player"

See `src/config.ts` for the full list of patterns.

### When to Actually Fix Stubs

Fix stubs when:
- The Java source has real logic that's not ported
- The function is called but returns incorrect data
- Tests fail because of the stub return

Don't fix stubs when:
- The simple return matches the Java implementation
- It's an architecture compatibility type (Netty→rak-rs)
- It's a trait default that specific types override

## Workflow for Porting

1. **Run analyzer** to get current state:

   ```bash
   bun run extract
   ```

2. **Check ready-to-port files**:

   ```bash
   jq '.readyToPort | sort_by(-.priority) | .[0:5]' output/dependencies.json
   ```

3. **Pick a file and port it** following the root `CLAUDE.md` guidelines

4. **Re-run analyzer** to verify:
   ```bash
   bun run extract
   ```

## Integration with Upstream Submodules

This tool uses upstream Java sources from all submodules:

| Submodule                         | Package Prefix                 | Rust Target                       |
| --------------------------------- | ------------------------------ | --------------------------------- |
| `upstream/GeyserMC/Geyser`        | `org.geysermc.geyser.*`        | `crates/geyserite-core/`          |
| `upstream/CloudburstMC/Protocol`  | `org.cloudburstmc.*`           | `crates/bedrock-protocol-rs/`     |
| `upstream/GeyserMC/MCProtocolLib` | `org.geysermc.mcprotocollib.*` | `crates/geyserite-protocol-java/` |
| `upstream/RaphiMC/MinecraftAuth`  | `net.raphimc.minecraftauth.*`  | `crates/geyserite-core/src/auth/` |

The analyzer:

- Compares Java translators against Rust ports
- Tracks which Java files have `//! Ported from:` references (supports multi-line bullet lists)
- Builds dependency graphs from **all** Java import statements (internal + external)
- Detects ported external deps using the same `//! Ported from:` header detection
- Shows which external upstream classes are blocking Geyser files from being ported

When you update upstream submodules, re-run the analyzer to see new work.

## Filtering by Crate/Directory

### Analyze only geyserite-core

```bash
jq '.items | map(select(.file | startswith("crates/geyserite-core")))' output/actionable.json
```

### Find stubs in translators

```bash
jq '.stubs | map(select(.file | contains("translator")))' output/stubs.json
```

### Find TODOs in session code

```bash
jq '.items | map(select(.file | contains("session")))' output/actionable.json
```
