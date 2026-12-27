# Port analyzer guide

The analyzer compares the Java sources in `upstream/` with the Rust crates and lists what may be
missing. It reports findings, it does not decide: whether something is a gap is decided by reading
the Java file at the pin and the Rust code.

## Running it

```bash
cd tools/port-analyzer
bun install                       # first time only
bun run extract                   # writes the reports to output/
bun run extract --check           # exits with 1 if work remains
bun test
```

`output/` is not committed. Never pass `--upload-gist` unless the user asks for it, it publishes the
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

A header only says that somebody has ported a class. `bun run parity` compares each Java method with the Rust functions
that say they are from it or have its name, and what those call: texts, numbers, constants, packets, calls, and what is
asked in conditions. Enum values, tables and constants are compared with what stands next to their name. It also checks
that every packet of each state and version has the same id, really gets to its translator and has bytes that the Java
library wrote. With those bytes the tests of both protocol crates compare the order and the type of the fields, for each
version. If a packet has none, `tools/java-wire-vectors` makes them.

Code for tests doesn't count as a port, with one exception: the tables in `crates/geyserite-core/tables/` are made by
modules that are only compiled for tests. The analyzer keeps such a module if it has a test named `..._table_fits`, and
leaves out its other tests. Name the test of a new table like that, or its Java methods look as if they were lost.

A finding says how close the port gets to what Java has:

- `nowhere`: no Rust file has it. Read these first. For `method`: no function belongs to the Java method.
- `elsewhere`: only Rust files that belong to other classes have it. Often the port just does it at another place.
- `class`: the port of the class has it, but not the function that should.
- `here`: the function asks something else, shown as `Java / Rust`, like `level<43 / level<42`. For `order`: the values of
  an enum have another order than in Java.

A finding that most likely is no gap, like a number that the port writes in another way, only is in `weak` in
`output/parity.json`. It isn't new or unread, and `--since` still counts it if the port had it before.

`bun run parity --since <commit>` is stricter, as it has our own code of before to compare with: it lists the Java methods
whose port has lost something that it had in common with Java, even a `0`, a `!` or one call of several. Moving code into
a new function is no loss. It also shows lists that have the same names in another order.

`bun run parity --measure` puts mistakes into a copy of our code and counts. On 2026-12-26, one mistake in each file:

| Where the mistake is | found by `parity` | found by `--since` |
| --- | --- | --- |
| in a function that belongs to a Java method | 37 % | 79 % |
| anywhere in the code of a ported file | 30 % | 63 % |

So no finding doesn't mean that the port is right. It can't see statements in a wrong order, a loop or a leak, and only tests, the
comparison with Java Geyser and real clients show behavior.

| File in `data/` | What it says |
| --- | --- |
| `explained.json` | findings that somebody has read, with the reason why they are none, or with `gap` that something is missing. If Java changes the method, the reason stops counting until `parity --confirm <class>` |
| `unread.json` | findings from before the check existed, which nobody has read. It gets shorter with `parity --accept`. What no Rust file mentions can't be in it, that needs a reason |
| `copied.json` | the libraries of others that we have copied, and what was in them before our changes |
| `coverage.json` | what has shown that a class works |
| `target.json` | the Geyser commit that our code goes by, `sync:resources --write` sets it |
| `ported.json` | files that are ported while the pin is still older, see `sync:done`, with the reason if no Rust file names them. `--compared <who>` for files that somebody has read completely against Rust: names that Rust doesn't mention then no longer hold back the pin, `sync:check` only counts them |
| `versions.json` | the commits of dependency versions that no tag names, and how somebody knows them |

## What `extract --check` fails on

- comments of severity high or medium, and stubs of severity high
- `todo!` and `unimplemented!`, also with a message
- Java files without a port or a reason
- missing headers in the crates that are ports, headers with a path that no upstream has, files that are never compiled

Everything else is in the reports to be looked at.
