# Port Analyzer

Analyzes porting progress for the Geyserite (Java → Rust) port. Provides intelligence about what's been ported, what's missing, and what to work on next.

## Features

1. **Comment Extraction** - TODOs, FIXMEs, placeholders, incomplete markers
2. **Porting Progress** - Missing headers, unimplemented macros, translator status
3. **Java File Coverage** - Which Java files have Rust ports (via "Ported from:" headers)
4. **Dependency Analysis** - Prioritizes work by analyzing import dependencies
5. **Stub Detection** - Finds functions with empty/placeholder implementations
6. **Visual Progress Badge** - SVG badge for GitHub README with auto-upload to Gist

## Usage

```bash
cd tools/port-analyzer
bun install
bun run extract
```

Options:

```bash
bun run extract --verbose        # Show each file being scanned
bun run extract --check          # CI mode: exit with code 1 if port incomplete
bun run extract --geyser <dir>   # Compare with another revision of Geyser, such as an extracted one during a sync
bun run extract --upload-gist    # Upload SVG progress badge to GitHub Gist
```

## Output Files

Generated in `output/` and **committed to VCS** for agent/contributor visibility:

> **After porting work, re-run and commit the updated output!**

| File                             | Description                                             |
| -------------------------------- | ------------------------------------------------------- |
| `actionable.json`                | TODOs, placeholders, skips, incomplete markers          |
| `porting.json`                   | Missing headers, macros, translator progress            |
| `dependencies.json`              | Dependency graph - what's ready to port, what's blocked |
| `stubs.json`                     | Functions with stub implementations needing real logic  |
| `geyserite-porting-progress.svg` | Visual progress badge (auto-uploaded to Gist)           |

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

## Locks

```bash
bun run locks            # about 5 seconds
bun run locks <dir>      # another directory with crates
```

Fails if threads could wait for each other for ever, because the Rust code

- takes a lock while the same thread already has it. Two `read()` are enough: the second one waits as soon as
  another thread wants to write.
- takes two locks in one order here and in the other order there.

It knows how long a guard lives in edition 2021, for example that the one in `run(lock.read().value())` lives until
`run` is done, and follows calls through functions, traits and closures. It prints the whole way from the first
lock to the second. A lock is a field of a type, so it can't tell two sessions apart.

The usual repair is a variable of its own for the value, so that the guard is gone before the next call. If a way
can't happen, it goes into `src/locks/exceptions.ts` with the reason. An exception that explains nothing
anymore fails, too, and so does a `read()`, `write()` or `lock()` whose type isn't known.

It is no proof. It doesn't see

- calls through a stored `Box<dyn Fn>`, a closure in a variable, a method as a value (`map(Self::value)`) or a channel
- macros that aren't usual code
- what a `Drop` does, and the locks in a `DashMap`
- a guard that comes out of an `if`, a `match`, a block or a tuple, or that is assigned later
- calls whose type it can't tell. It prints how many of them have the name of a method of ours. Most are methods of the
  standard library, such as `clone`.

What waits for a channel or an answer isn't checked either. The tests of `e2e/README.md` with `deadlock-detection`
find what really happens there.

## Integration with Upstream Workflow

This tool works with the `upstream/` submodules:

1. **Before porting** - Run analyzer to see current state
2. **Pick work** - Use `dependencies.json` to find highest-impact files
3. **After porting** - Re-run to verify progress

The tool uses the upstream Java source in `upstream/GeyserMC/Geyser` for comparison.

## Standalone-Only Analysis

Every Java file of `core/`, `api/`, `common/` and `bootstrap/standalone/` counts. The files that
don't belong to Standalone at all are listed in `OUT_OF_SCOPE` (`src/config.ts`), each group with its
reason: the other platforms, the window of Standalone, the annotation processors and
`package-info.java`. The tool prints how many files each reason leaves out.

It doesn't follow imports from `GeyserStandaloneBootstrap.java`, because Java needs no import for
classes of the same package, and Geyser finds its translators by annotation.

A file that needs no port stays in the reports, with its reason from `NOT_PORTED`.

## Progress Badge

The tool generates an SVG progress badge showing porting completion:

![Porting Progress](https://gist.githubusercontent.com/robinbraemer/b340d9a85a64d5a26bb396e7bc12f6f4/raw/geyserite-porting-progress.svg)

**Auto-update:**

```bash
# After porting work
bun run extract --upload-gist
```

The badge is hosted on GitHub Gist and can be embedded in the main README.
