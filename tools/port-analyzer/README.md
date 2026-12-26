# Port analyzer

Tells what is ported, what is missing, and what a newer Geyser changes.

```bash
cd tools/port-analyzer
bun install
```

| Command | What it answers |
| --- | --- |
| `bun run extract` | Which Java files have no port? Which code is unfinished? `--check` fails if there is any |
| `bun run parity` | What do Java methods mention that their port doesn't? Which packets aren't handled? Fails on new findings |
| `bun run parity <Class> --map` | The same for one class, with the Rust function of each Java method |
| `bun run sync:status` | How far are we behind? Every upstream commit since our pins, what it touches, what is left of it |
| `bun run sync:plan` | What changed from our pin to the newest Geyser and its dependencies, in the order to port it |
| `bun run sync:done <file or batch>` | Remembers that something of the plan is ported |
| `bun run sync:resources [--write]` | Which copied and generated files are outdated? |
| `bun run sync:check` | Is anything of the range left before the pin moves? |
| `bun run sync:pin [--write]` | Can all pins move now, and if not, why? Moves and stages them |

They all read other commits of the submodules without checking them out. `--help` lists the options, such as
`--no-fetch` and `--rust <commit>`, which looks at an older state of our code. How to use them together is in
[Moving to a newer Geyser](../../.agents/skills/geyser-upstream-audit/references/upstream-source-workflow.md), and how to
judge what they find in the [guide](../../.agents/skills/geyser-analyzer-triage/references/port-analyzer-guide.md).

What `sync:status`, `sync:plan` and `parity` write to `output/` is not committed. What people decide is in `data/`.

Options of `extract`:

```bash
bun run extract --verbose        # Show each file being scanned
bun run extract --check          # Exit with code 1 if the port is incomplete
bun run extract --geyser <dir>   # Compare with another revision of Geyser, such as an extracted one during a sync
bun run extract --upload-gist    # Upload SVG progress badge to GitHub Gist
```

## Reports of `extract`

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
