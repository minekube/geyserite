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
| `bun run parity --since <commit>` | What has our work since then taken away from the ports? Also for refactorings |
| `bun run parity --measure` | Which share of mistakes does this find? Puts them into a copy of our code, takes about a minute |
| `bun run copied <path> <original>` | Writes down what the original of a copied library is, so that only our changes in it count |
| `bun run report` | How far is the port, and what shows that it is right? One page for people, `output/report.html`, with four steps for each class: ported, compared by text, compared by running, live tested |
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

What the commands write to `output/` is not committed. What people decide is in `data/`.

Options of `extract`:

```bash
bun run extract --verbose        # Show each file being scanned
bun run extract --check          # Exit with code 1 if the port is incomplete
bun run extract --geyser <commit> # Compare with another Geyser than the one in data/target.json
bun run extract --upload-gist    # Upload SVG progress badge to GitHub Gist
```

## Reports of `extract`

In `output/`, each also as text:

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

## Standalone-Only Analysis

Every Java file of `core/`, `api/`, `common/` and `bootstrap/standalone/` counts. The files that
don't belong to Standalone at all are listed in `OUT_OF_SCOPE` (`src/config.ts`), each group with its
reason: the other platforms, the window of Standalone, the annotation processors and
`package-info.java`. The tool prints how many files each reason leaves out.

It doesn't follow imports from `GeyserStandaloneBootstrap.java`, because Java needs no import for
classes of the same package, and Geyser finds its translators by annotation.

Libraries of others that we have copied are in `data/copied.json`, with source, version, licence and the ids of
their original files. A TODO of the original isn't ours. One that we add is, and a file that we add there needs
its origin like every other.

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
