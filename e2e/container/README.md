# Memory of the server in a container

`run.sh` starts a server image with a hard memory limit, and real clients with their Java servers in a second container.

    WALK=1 CHUNKS=<region files> ./run.sh <image> 60m 10,50,100 60

## 60m, 100 walking players, without a processor for 1 and 2 seconds

Needs Docker with cgroup v2, Bun, and a folder with the region files (`.mca`) of a real overworld, which isn't in here. From the root of
the repository, on the machine that measures:

```sh
docker build -t geymem:tools e2e/container
# The test program: players and Java servers. In the same Debian as it runs in, for the machine's own architecture
docker run --rm -v "$PWD":/build -v geymem-target:/target -e CARGO_TARGET_DIR=/target -e CARGO_PROFILE_RELEASE_LTO=false \
  -e CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 -w /build rust:1.96-bookworm bash -c 'cargo test --locked --release -p geyserite-test-harness --test memory --no-run &&
  cp "$(ls -t /target/release/deps/memory-* | grep -v "\.d$" | head -1)" e2e/container/harness'
CHUNKS=<region files> e2e/container/stops.sh <image of the server> 60m          # LOCK=1 for agent/program-pages
```

A run takes about two minutes and ends with three tables: `steady.ts` (memory and files read again), `stalls.ts` (what each stop costs, and
PASSED or NOT PASSED), `late.ts` (how late the players answer the Java servers). If the server is stuck, the run is stopped after 20 seconds of that (`PATIENCE`).

**Compared with the Mac:** the 60m of there only cover the memory of the program and its files, not sockets and page tables. Where Linux counts these
(`kernel` in `memory.txt` isn't 0, then `stalls.ts` says so and `held` has them in it), up to 15 MB come on top at a stop of 2 seconds. So do it with
64m as well, or start the machine with `cgroup.memory=nokmem,nosocket`. How much the system reads around a missing page is in
`/sys/block/<disk>/queue/read_ahead_kb`: write it down with the result.

The options are at the top of `run.sh`. Each run writes `out/<day>-<time>-<limit>-<transport>/`; `about.txt` has the table.

## When a run with a limit counts as passed

**Look at the files that are read again and at the round trips. Neither "no OOM kill" nor "healthy" says anything.**

With too little memory, Linux doesn't end the server at first. It drops pages of the program from memory and reads them from the
disk again as soon as they are needed. The server then hardly gets anything done, but it runs, and its health check still passes.

Seen on 26 December with a limit of 60 MB: eight players were in the game, and the next ones didn't get in. **176 GB of its own files
were read again in 75 seconds.** Linux reported no OOM kill, no restart, and `healthy` until the end.

All of these have to be true:

1. **All players are in the game and walk**, and stay until the end of the step. Players who stand are a second number, not the proof.
2. **Hardly any files are read again.** This is `workingset_refault_file` in the `memory.stat` of the cgroup, column `refaults` in
   `memory.txt` and in the table. It counts pages of 4 KB, and here only what is added during the step counts, after everybody has joined.
3. **The round trips are as with much memory.** Run the same step once with a limit of 512 MB on the same machine, and compare.
4. No OOM kill and no restart. Necessary, but not enough.

**For number 2, 250 pages per second (1 MB/s) is a suggestion.** Measured with 60 MB, 100 players and int/mem264s on 26 December: 176 with
`thp:never`, 525 without, both with good round trips. Failed runs had 150,000 and more. `steady.ts <run>` shows it for the time in which
all players are in, the table of `steps.ts` has the joining in it. `run.sh` itself only stops a run at more than 1 GB per second, to protect the machine.
That it wasn't stopped does not mean that it passed.

`pgmajfault` (column `major_faults` in `memory.txt`) shows the same from the other side: how often the server had to wait for the disk.

## What the limit covers

- **`anon` + `file` count** on every system: the memory of the process, and the pages of files that it uses, its own program included.
- **Look at `held` and not at `anon`.** `held` is `memory.current` without files. Where Linux joins small pages to larger ones (OrbStack: 16 KB),
  what the allocator gives back in part leaves `anon`, but stays charged. That was 1 to 19 MB (column `hidden`). `_RJEM_MALLOC_CONF=thp:never`
  avoids nearly all of it: `SERVER_ENV="-e _RJEM_MALLOC_CONF=thp:never"`.
- **The highest value counts for the limit**, not the middle one: `held max`.
- **`kernel` and `sock` count as well on normal Linux**: page tables, stacks of threads, buffers of sockets. **In OrbStack they don't**, as its kernel
  runs with `cgroup.memory=nokmem,nosocket`. There, `files.sh` calculates them (column `k. calc`; 1.3 to 1.7 MB with 100 players and int/mem264s, up to 4.0 for a moment).
  So on the Mac a limit of 60 MB stands for 64. Say it with every result: *anon and file enforced, kernel part calculated*.
- No swap (`--memory-swap` is the same as the limit), otherwise the limit means nothing.

## Only compare what is the same

- **The final numbers need the image that we publish**, with LTO. Builds without it are only for finding things.
- **Chunks:** with `CHUNKS=` they come from a real world. The made up ones can't be packed well and need three to four times as much memory.
- **The longest tick, allocated memory and waiting packets** come from the server's own `/stats` (`stats.sh`, every 5 s). Whoever asks it as well
  starts the longest tick anew. A tick has 50 ms.
- **Nobody else beside it:** `about.txt` says NOT ALONE if geybench-* or hunt-* ran at the same time. It doesn't notice builds.
- **Groups:** the highest number of players is spread over `WORLDS`. With 10 players and 20 worlds everybody is alone. For groups of five take `10,50,100` or `WORLDS=2`.
- **Page size:** a server for ARM needs jemalloc with 4 KB pages, otherwise it needs about a quarter more.
- CPU and round trips mean little while the machine does other work. `about.txt` has the load.

## The server's own files count only since 26 Dec, 05:20

What an earlier container with the same image has read stays in the page cache of the machine and doesn't count for the next container, up to 28 MB. `run.sh` therefore takes the files of the image, and only those, out of the cache before each start (`cold.txt`, one line in `about.txt`). Older runs may only be compared by `held`. To check: `mapped` in `memory.txt` is about 28 MB before the first player if everything counts.
