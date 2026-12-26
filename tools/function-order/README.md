# The functions of the program, sorted by use

Of 25.6 MB of code, the functions that ran for our test players have 4.9 MB, spread over the whole program. The system keeps whole
pages, so that is 8.5 MB in pages of 4 KB, and 18.3 MB in blocks of 64 KB. If the linker puts these functions next to each other, it is
5.2 and 5.4 MB. That is calculated from their places in the release for amd64 (baa359f1, with LTO), not measured in a container yet.

- `build.sh` builds the release, for the Dockerfile and the published programs. It warns if the order wasn't used, or if less than two
  thirds of the names were found.
- `ordering-cc.sh` takes the place of the linker and gives lld the order.
- `check.sh` fails unless the functions lie next to each other in a finished program, and a release is only published if it passes. If
  names are missing, it only warns. CI on main looks for that too, with `--names` and its debug build, in
  which only half of them have to be, as a new list has three quarters there.
- `functions.txt` has the names, without the hashes that change with every build. **An old list never breaks a build**: names that are
  gone do nothing, and new functions lie behind the others. Update it after that warning, and after an update of Rust, as names can look
  different then. Run `release.yml` by hand without a tag after such an update, which publishes nothing.

## Making the list

`record.sh` runs the program under qemu, which logs each block of instructions the first time it runs. It covers six players who join,
walk through real chunks in two worlds for 25 seconds and leave, once with RakNet and once with NetherNet, and `geyserite --health`. Not
covered: forms, books, most inventories, other dimensions, extensions, errors, joining again and real Xbox accounts. Such code still
works, it only lies further away.

The list of today was made differently, from baa359f1 on amd64: 3966 names are functions that a debugger saw running, with ten walking
players over RakNet and five over NetherNet. The other 322 are from an older recording with `record.sh` on arm64.

`record.sh` needs Linux, Docker, Bun, GNU c++filt (binutils), and a folder with region files (`.mca`) of a real overworld. The test `memory`
with `--chunks` is on the branch `agent/memory-harness-chunks` until it is merged. From a clean checkout of that:

```sh
(cd tools/function-order && bun install --frozen-lockfile)
tools/function-order/build.sh
CARGO_PROFILE_RELEASE_LTO=off cargo test --release -p geyserite-test-harness --test memory --no-run  # names the harness at the end
tools/function-order/record.sh target/release/geyserite <harness> <region files> . raknet raknet
tools/function-order/record.sh target/release/geyserite <harness> <region files> . nethernet nethernet
bun tools/function-order/functions.ts target/release/geyserite tools/function-order/functions.txt raknet nethernet
```
