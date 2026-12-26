# Building fast

`geyserite-core` has about 157,000 lines in one crate, so nearly every change compiles all of it. These settings help on a Mac:

```bash
export CARGO_INCREMENTAL=1 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
cargo test -p geyserite-core --lib some_test
```

- **Only the crate you change**, with `-p`. `--workspace` is for the end.
- **Incremental builds: yes.** They save about 70 % of the processor time after a change. Cargo has them on by default, except for
  `--release`. Turn them off only where nothing is built twice, as in CI, or if the disk is full.
- **No debug information**, unless you use a debugger. The backtrace of a panic has the names of the functions, but no lines.
- **sccache: no.** It saved nothing here, see below.

## Another worktree

On a Mac, a copy of a finished `target` takes a second and shares its space on the disk until files change:

```bash
git worktree add ../geyserite-2
cp -Rc target ../geyserite-2/target
cd ../geyserite-2 && find crates -name '*.rs' -exec touch {} +
```

Never leave out the last line. Cargo compares the times of files: if the copied `target` is newer than the source, it takes the old
program for up to date and tests that, without a word. Both worktrees need the same settings and the same version of Rust.
Copy while nothing is being built.

## What it costs

`cargo test -p geyserite-core --lib --no-run`, with 4 jobs and Rust 1.96.1, on a Mac with 12 cores on 26 December 2026. One run each.
The Mac was busy with other builds, so compare the processor time. The builds took 1.2 to 8 minutes, and would be faster on a quiet Mac.

| | Processor time |
| --- | ---: |
| Everything, from scratch | 311 s |
| One line changed, not incremental | 46 s |
| One line changed, incremental | 12 to 15 s |
| New worktree with a copied `target`, one line different | 69 s |
| From scratch, while sccache fills its cache | 536 s |
| New worktree with sccache, which had everything it asked for | 304 s |

| On the disk | |
| --- | ---: |
| `target`, not incremental | 1.2 GB |
| `target` after a change from one to the other, so with both | 2.3 GB |
| What the copied `target` took on its own after its first build | 0.8 GB |

`target` grows with every setting and version of Rust you build with. Delete it when a worktree is done.

After a change, about 57 % of the time in the compiler goes into reading and checking the code, 33 % into machine code and 4 % into
linking. So a faster linker does not help much.
