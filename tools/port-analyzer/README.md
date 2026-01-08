# Port Analyzer

Analyzes porting progress for the Geyserite (Java → Rust) port. Provides intelligence about what's been ported, what's missing, and what to work on next.

## Features

1. **Comment Extraction** - TODOs, FIXMEs, placeholders, incomplete markers
2. **Porting Progress** - Missing headers, unimplemented macros, translator status
3. **Java File Coverage** - Which Java files have Rust ports (via "Ported from:" headers)
4. **Dependency Analysis** - Prioritizes work by analyzing import dependencies
5. **Stub Detection** - Finds functions with empty/placeholder implementations

## Usage

```bash
cd tools/port-analyzer
bun install
bun run extract
```

Or with verbose output:

```bash
bun run extract:verbose
```

## Output Files

Generated in `output/` and **committed to VCS** for agent/contributor visibility:

> **After porting work, re-run and commit the updated output!**

| File                | Description                                              |
| ------------------- | -------------------------------------------------------- |
| `actionable.json`   | TODOs, placeholders, skips, incomplete markers           |
| `porting.json`      | Missing headers, macros, translator progress             |
| `dependencies.json` | Dependency graph - what's ready to port, what's blocked  |
| `stubs.json`        | Functions with stub implementations needing real logic   |
| `comments.json`     | All comments (for full context)                          |

## Key Queries

### What's ready to port next?

```bash
jq '.readyToPort | sort_by(-.priority) | .[0:10]' output/dependencies.json
```

### What translators are missing?

```bash
jq '.translators | map(select(.ported == false))' output/porting.json
```

### High-priority TODOs?

```bash
jq '.items | map(select(.severity == "high"))' output/actionable.json
```

### Stub functions needing implementation?

```bash
jq '.stubs | map(select(.severity == "high"))' output/stubs.json
```

## Integration with Upstream Workflow

This tool works with the `upstream/` submodules:

1. **Before porting** - Run analyzer to see current state
2. **Pick work** - Use `dependencies.json` to find highest-impact files
3. **After porting** - Re-run to verify progress

The tool uses the upstream Java source in `upstream/GeyserMC/Geyser` for comparison.

## Standalone-Only Analysis

This tool only analyzes Java files reachable from the **standalone CLI** entry point:
- Traces imports from `GeyserStandaloneBootstrap.java`
- **Excludes** platform-specific code (Spigot, BungeeCord, Velocity, Fabric, NeoForge)
- **Excludes** standalone GUI (only CLI is ported)

This focuses the analysis on what actually needs to be ported for geyserite.
