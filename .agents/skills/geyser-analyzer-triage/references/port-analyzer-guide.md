# Port analyzer guide

The analyzer compares the Java sources in `upstream/` with the Rust crates and lists what may be
missing. It reports findings, it does not decide: whether something is a gap is decided by reading
the Java file at the pin and the Rust code.

## Running it

```bash
cd tools/port-analyzer
bun install                       # first time only
bun run extract                   # writes the reports to output/
bun extract.ts -o /tmp/analysis   # writes them somewhere else
bun run extract --check           # exits with 1 if work remains
bun test
```

`output/` is committed as a checkpoint. While you work, write to another directory, and commit new
reports on their own. Never pass `--upload-gist` unless the user asks for it, it publishes the
progress badge.

## What a Rust file says about its origin

```rust
//! Ported from: org/geysermc/geyser/session/cache/BookEditCache.java
```

- One line per Java file, or `//! Ported from:` with a list below. The path starts at the package.
- It goes on the file that has the behavior. A directory counts for nothing, name its files.
- A file of geyserite-core that has no Java origin says why:
  `//! No Java counterpart: Geyser gets this from the library Guava.`
- Only files that the compiler sees count. A file that no `mod` declares is reported.

The analyzer looks every path up in the submodules. It reports a path that no upstream has. A path
that is only in the history of a submodule (removed, or newer than the pin) is listed separately.

## Java files without a port

`dependencies.json` lists the files that belong to Standalone (all but `OUT_OF_SCOPE`) and no header names: `readyToPort` if
all their dependencies are ported, `blocked` if not. For each of them:

1. Read the Java file. If its behavior is missing in Rust, port it.
2. If the behavior is already there, add the header to the file that has it.
3. If it will never have a port, add it to `NOT_PORTED` in `src/config.ts` with the reason. The
   report lists these files with their reason.

```bash
jq '.readyToPort | sort_by(-.priority) | .[] | [.javaFile, .priority]' output/dependencies.json
jq '.notPorted' output/dependencies.json
jq '.missingHeaders, .orphanFiles, (.unknownJavaRefs | map(select(.why == "unknown" or .why == "removed")))' output/porting.json
```

## Comments (`actionable.json`)

| Severity | Meaning                                                                                 |
| -------- | --------------------------------------------------------------------------------------- |
| high     | says that something is missing: `TODO`, `FIXME`, "not yet implemented"                  |
| medium   | "not ported", "placeholder", "temporary", or a parameter that is ignored without reason |
| low      | `NOTE`, `WARNING`, or an ignored parameter with a known reason                          |

A parameter has a known reason if its function belongs to a trait, if the function is passed as a
value, or if its comment says what Java does.

## Stubs (`stubs.json`)

Functions that do nothing, return a constant or only panic. The severity is high for `None`,
`Ok(())`, empty values, empty bodies and panics, and medium for `false`, `0` and similar. It is low
for the default body of a trait method, and if the comment of the function says what Java does or
that there is no Java counterpart. `todo!` and `unimplemented!` are always high.

Such a comment has to be true: read the Java method first, then write what it does. A comment that
only makes a finding low is a lie in the code.

## Java methods against their port (`parity`)

A header only says that somebody has ported a class. `bun run parity` compares what each method, field and enum value
mentions (texts, numbers, constants, packets) with the Rust files that name the class, and the packets that Java registers
and handles in each state and version with ours.

- `nowhere`: no Rust file has it. Read these first.
- `elsewhere`: only Rust files that belong to other classes have it. Often the port just does it at another place.
- It can't see a wrong order, a wrong condition, a loop or a leak. No finding doesn't mean that the port is right.

| File in `data/` | What it says |
| --- | --- |
| `explained.json` | findings that somebody has read, with the reason why they are none, or with `gap` that something is missing |
| `unread.json` | findings from before the check existed, which nobody has read. It only gets shorter |
| `coverage.json` | what has shown that a class works |
| `target.json` | the Geyser commit that our code goes by, `sync:resources --write` sets it |
| `ported.json` | files that are ported while the pin is still older, see `sync:done` |

## What `extract --check` fails on

- comments of severity high or medium, and stubs of severity high
- `todo!` and `unimplemented!`, also with a message
- Java files without a port or a reason
- missing headers in the crates that are ports, headers with a path that no upstream has, files that are never compiled

Everything else is in the reports to be looked at.
