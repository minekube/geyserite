# Building

## What you need

[Rust](https://rustup.rs), a C compiler, and on Linux and macOS make:

- **Debian and Ubuntu:** `apt install build-essential`
- **Alpine:** `apk add build-base`. The program needs no libraries and runs on every Linux
- **macOS:** `xcode-select --install`
- **Windows:** the "Desktop development with C++" of the [Build Tools for Visual Studio](https://visualstudio.microsoft.com/downloads/), which Rust offers to install

```bash
cargo build --release          # target/release/geyserite
```

## Building fast

The fastest loop of editing, building and testing is plain cargo, without a build cache or another build system:

```bash
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0   # once per shell
cargo test -p geyserite-core --lib some_test                  # the first build takes 311 s of processor time
cargo test -p geyserite-core --lib some_test                  # the next one, with one line changed, 12 to 15 s
```

`geyserite-core` has about 180,000 lines in one crate, so nearly every change compiles all of it. That is why these matter:

- **Only the crate you change**, with `-p`. `--workspace` is for the end.
- **Incremental builds: yes.** They save about 70 % of the processor time after a change. Cargo has them on by default, except for
  `--release`, and nothing in this repository turns them off. Make sure that `CARGO_INCREMENTAL=0` is not set in your shell. CI has them off,
  as it builds nothing twice.
- **No debug information**, unless you use a debugger. The backtrace of a panic has the names of the functions, but no lines.
- **sccache: no.** It saved nothing here, see below.

## For Windows

Windows needs nothing but [Rust](https://rustup.rs) and the C compiler of the
[Build Tools for Visual Studio](https://visualstudio.microsoft.com/downloads/). `cargo build --release` and `cargo test --lib --bins --tests` work as everywhere
else; the benchmarks need Linux or macOS. What asks Windows for something is in the crate [`geyserite-windows`](../crates/geyserite-windows).

From Linux or a Mac, [cargo-xwin](https://github.com/rust-cross/cargo-xwin) downloads what is missing, about 600 MB, and finds out whether it still compiles. It
needs `clang-cl`, `llvm-lib` and `lld-link` of LLVM:

```bash
rustup target add x86_64-pc-windows-msvc
cargo xwin clippy --target x86_64-pc-windows-msvc --workspace --lib --bins --tests
```

CI runs the tests on Windows after each merge, and in pull requests that change something that is only for it. For any other branch:
`gh workflow run ci.yml --ref <branch> -f only-windows=true`.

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

## With a changed geyserite-minecraft-auth

[`crates/geyserite-minecraft-auth`](../crates/geyserite-minecraft-auth) is a part of MinecraftAuth and under the LGPL, so everybody who has the program
may change that part and use the program with it. All that is needed is in this repository:

1. Get the source of the version you have. `geyserite --version` says which one it is: `git clone --branch v0.1.0 https://github.com/minekube/geyserite`
2. Change `crates/geyserite-minecraft-auth`, or put your own crate with the same name and the same public functions in its place.
3. `cargo build --release` makes `target/release/geyserite`, and `docker build -t geyserite .` the image. Use it instead of the
   published one, nothing checks where it comes from.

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
