# The functions of the program, sorted by use

Only a small part of the code ever runs, but it is spread over the whole program. The system loads the program in pieces of up to
64 KiB and more, so most of what is in memory is never used. In the releases, the functions that run lie next to each other.

- `ordering-cc.sh` takes the place of the linker and gives lld the order. The Dockerfile and the releases use it.
- `functions.txt` has the names, without the hashes that change with every build. **An old list never breaks a build**: names that are gone
  do nothing, and functions that are new lie behind the others. How many names were found is in `target/release/deps/*.function-order`.
- Record it again after an update of Rust, as names can look different then, or when less than two thirds are found.

`record.sh` runs the program under qemu, which logs each block of instructions the first time it runs. It covers players who join,
walk through real chunks and leave, and the health check. Not covered: forms, books, most inventories, other dimensions,
extensions, errors and real Xbox accounts. Such code still works, it only lies further away. Build with
`RUSTFLAGS="-C symbol-mangling-version=v0"` for it, then:

```sh
tools/function-order/record.sh <program> <harness> <region files> <repository> raknet raknet
tools/function-order/record.sh <program> <harness> <region files> <repository> nethernet nethernet
bun tools/function-order/functions.ts <program> tools/function-order/functions.txt raknet nethernet
```

Cargo doesn't notice a changed list. Without another change, delete `target/release/deps/geyserite-*` first.
