# Moving to a newer Geyser

The submodules in `upstream/` are read-only. Fetch them, and read other commits with
`git show <commit>:<path>` and `git diff <old> <new> -- <path>`. Never pull, check out or edit them,
`sync:pin` moves them.

**The pin of `upstream/GeyserMC/Geyser` says what is ported completely.** It moves at the end, together with the
pins of the dependencies. Geyser decides which version of a dependency we need: a newer Protocol,
MCProtocolLib or mappings that Geyser doesn't use yet stays out.

## The loop

All commands run in `tools/port-analyzer`, after `bun install`.

| Step | Command | What you do |
|---|---|---|
| 0. Look | `bun run sync:status` | Says how far we are behind each upstream, commit by commit |
| 1. Plan | `bun run sync:plan` | Fetches, and writes the work into `output/sync-plan.md` and `.json`. `--to <commit>` for another target than the newest commit |
| 2. Resources | `bun run sync:resources --write` | Copies and generates palettes, items, mappings, languages, codecs and tables again, and sets `data/target.json`, which the other commands go by |
| 3. Port | | The batches from top to bottom, see `$geyser-port-batch` |
| 4. Mark | `bun run sync:done <file or batch>` | Only what is ported. A file that no Rust file names needs `--because <reason>`. `--compared <who>` only if somebody has read the whole file against Rust. If Java changes the file again, it is open again |
| 5. Compare | `bun run parity` and the comparison with Java Geyser | See `$geyser-analyzer-triage` and `$geyser-equivalence-testing` |
| 6. Check | `bun run sync:check` | Fails while anything of the range is left |
| 7. Pin | `bun run sync:pin --write` | Refuses while `sync:check` or `extract --check` fail. Else it moves all pins and stages them, for one commit |

Commit `data/ported.json` with the port, so that others see what is done.

## What the plan knows

- **Net changes.** Each file is compared between the pin and the target. States in between don't matter,
  don't port commit by commit.
- **Dependencies.** For a tag or a submodule of Geyser the commit is certain. For a snapshot like
  `3.0.0-20261129.211426-8` it takes the newest commit of all branches at the time of the build. If something
  looks odd, compare the commit with the `-sources.jar` of that build. "Not found" means: look it up.
- **What needs no work,** with the reason: other platforms, tests, comments and imports only, and files
  that will never have a port (`NOT_PORTED` in `src/config.ts`). A changed class of a dependency that no Rust file
  names is listed here as well, as no port gets outdated. A new one is open.
- **Order.** Dependencies come first, then the parts of Geyser that use little of the others. "Also uses later
  batches" says where two parts need each other: port them together.
- **New things that Rust doesn't mention:** texts, numbers, constants and packets that are new in the Java
  method. An empty column doesn't mean that nothing changed, read the diff.
- **Proven by:** how we know that the old port works (`data/coverage.json`). `only read` and `unit` need a live test
  when they change.

## What it doesn't know

It compares files, not behavior. A changed condition or order without a new value only shows up as a changed method.
A library that isn't in the table (Netty, Cumulus, Configurate) has to be read by hand if `gradle/libs.versions.toml`
changes it. The `GeyserIntegratedPack` has no pin upstream, `resources/GeyserIntegratedPack.md` says how it is built.
