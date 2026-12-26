# What was tried

Numbers are from December 2026, for the reason and not as a promise. Add a line when you tried something, also if it failed.

## In, and why it stays

| What | Why |
| --- | --- |
| Values that are equal are there once (`interner.rs`, `Arc` with copy on write) | Registries, tags, recipes, skins and metadata of 100 players on one server are the same. 10 players at one place: 15 MB of heap each before, 2 MB after smaller and shared chunks alone |
| Entries leave the table with their last owner | With only a `Weak`, the bytes of an `Arc<[u8]>` stay. 63 players who had left kept 31 MB |
| Chunks are packed with a coder of our own (`packed_section.rs`) | 2.4 KB for a real chunk of the overworld, zstd needs 4.1 KB, unpacked palettes 19 KB. Unpacking a section takes 15 to 40 us |
| Chunks that nobody reads go to a file if there is a limit (`byte_store`) | The largest part of a player's memory, and rarely read. Never in a `tmpfs`, which counts as memory |
| Mappings are tables in the program (`crates/geyserite-core/tables`) | 15 MB of objects became 1 MB. The kernel can drop pages of the program |
| jemalloc with pages of 4 KB, 2 arenas, small thread caches, `thp:never` | By itself it takes 64 KB on ARM, and each page stays as long as one object is in it. Empty after 100 players: 85 MB before, 34 after |
| zlib states in a pool, blocks that several players get are compressed once | A new state for each small packet was 75 KB of memory each time |
| Queues have only room for what waits, and one limit in bytes | A slow client or server must not fill the memory of all |

## Refused, and why

| Idea | Why not |
| --- | --- |
| Tell the kernel to drop the code after the start (`madvise(MADV_DONTNEED)`) | Only the RSS gets smaller. The pages stay in the cache of files and count for the container, and hot code is then thrown out first |
| No reading ahead for the program (`MADV_RANDOM`) | 45 instead of 74 players at the same limit. Smaller data helps, another way of reading doesn't |
| Keep one zlib state for each player | About 300 KB each. A pool of states does it |
| Share equal sections between different chunks | 0 to 4 % are equal in real worlds. The same chunk for several players is what repeats |
| Entities as plain tables instead of objects | 2 MB for 100 players, for a change of 21,000 lines |
| Fold functions with the same code in the linker | At most 2.4 of 24 MB, and it needs another linker |
| `panic = "abort"` | A broken packet of one player would end the game of all |
| Refuse joins while memory is short | Decision of the project: the server waits, not the players. Also, 75 % is the wrong line for a small and for a large container |
| A list of the most expensive clients who have to leave | Hits the honest login, which is the largest for a moment. See the traps in the porting lessons |
| sccache for our own work | [docs/building.md](../../../../docs/building.md): from scratch slower, with a full cache hardly faster |

## Open

- Everybody at once is the largest peak.
- Half of the processor time of a join is zlib. A chunk that is compressed once for all would save the most.
- Few numbers for x86-64, for LTO and for NetherNet.
