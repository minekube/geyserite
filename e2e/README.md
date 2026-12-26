# Geyserite E2E Tests

End-to-end tests for the Geyserite Bedrock→Java proxy.

## Whole sessions on a real server

One command proves without a human that players can really play. Clients in Rust join a Paper server
through the proxy, over RakNet and NetherNet, and check everything they receive:

```bash
cargo test -p geyserite-test-harness --test live                  # all scenarios, about two minutes
cargo test -p geyserite-test-harness --test live -- chest horse   # only those with these in their names
cargo test -p geyserite-test-harness --test live -- load          # twenty players for three minutes
cargo test -p geyserite-test-harness --test live -- --list
```

It needs Docker and nothing else. It builds the proxy, starts it on free ports, and starts the
Paper server as the container `geyserite-e2e-paper` (`paper-live` in `docker-compose.yml`), which it
removes at the end. The logins are not checked, so nobody needs a Microsoft account.

| Scenarios | What they prove |
|-----------|-----------------|
| `join::` | Joining over both transports, leaving, joining again at once and ten times in a row, resource packs, a client that vanishes |
| `versions::` | A client of every supported version of the game does everything once: chunks, a chest, breaking and placing, walking, chat, the scoreboard, being kicked. Blocks, items and mobs its version lacks are something else for it. Clients that are too old or too new read which versions work |
| `players::` | Several players see each other with skin, name, equipment and movement. Abilities, operator level, inventory, health and position belong to the right one |
| `world::` | Chunks, block changes, breaking and placing, a chest, death and respawn, the Nether and the End, long teleports, another view distance while playing |
| `blocks::` | Every block state of the Java version is the block of the mappings, in chunks and as a single change, with water in the second layer. Block entities have the data upstream sends |
| `catalog::` | Every item is the item of the mappings and is unchanged on the server after it was moved, also with components. Creative menu, pick block, dropping and deleting |
| `texts::` | Writing and signing a book, long pages, signs on both sides, turning pages at a lectern |
| `builder::` | What an operator sets in command blocks and structure blocks |
| `entities::` | Mobs, dropped items, item frames, armor stands, riding a horse, trading with a villager |
| `workstations::` | Anvil, smithing table, brewing stand, beacon, stonecutter, cartography table, loom, enchanting table, grindstone, trades: what the client may take, what the server has afterwards |
| `items::` | Moving, splitting and dropping stacks, armor and offhand, crafting while the recipes are loaded again, crossbows, buckets and boats that go where the player clicks, where a lodestone compass points to |
| `talk::` | Chat, commands, dialogs that are answered as forms, a transfer to another server |
| `load::` | Twenty players join, walk, build and leave all the time. Nobody gets stuck and the memory does not grow. Only runs if it is named |

In every scenario each packet of the proxy has to be known, to decode completely, and to be written
again by our codec with the same bytes. It also has to make sense: no packet is about an entity that
the client has never seen. The log of the proxy has to stay free of errors, and nobody may stay on
the server.

| Variable | Description |
|----------|-------------|
| `GEYSERITE_BIN` | Another binary of the proxy instead of the one of this checkout |
| `GEYSERITE_LIVE_KEEP_PAPER` | Lets the Paper server run at the end and uses it again, which saves its start |
| `GEYSERITE_LIVE_PAPER_NAME` | The name of the container of the Paper server, `geyserite-e2e-paper`. Two checkouts that test at the same time need different names and different values for both ports |
| `GEYSERITE_LIVE_PAPER_PORT`, `GEYSERITE_LIVE_RCON_PORT` | The ports of the Paper server, 25580 and 25581 |
| `GEYSERITE_LIVE_LOAD_SECONDS` | How long the twenty players play, 180 |
| `GEYSERITE_LIVE_CLIENT_LOG` | What the clients log, such as `bedrock_protocol_rs=debug` |
| `RUST_LOG` | What the proxy logs. Its log is in `target/tmp/proxy.log` |

The clients are in `crates/geyserite-test-harness/src/client`, the scenarios in `tests/live` next to it.

## The same as the Java Geyser

The same players do the same things through Geyserite and through the original Geyser Standalone, on
the same Paper server, and every packet they get is compared, field by field:

```bash
cargo test -p geyserite-test-harness --test compare                          # everything, about half an hour
cargo test -p geyserite-test-harness --test compare -- join containers       # only scenarios with these in their names
cargo test -p geyserite-test-harness --test compare -- --list
cargo test -p geyserite-test-harness --test compare -- join --show=PlayerList  # both versions of a packet
```

The Java Geyser runs as the container `geyserite-compare-java`. It is the build that speaks to the
Java version of this checkout, `JavaBuild` in `src/process.rs` names it and its hash, and it is
downloaded once into `target/tmp/java-geyser`. The server is `geyserite-compare-paper`, whose data
pack has a dimension with every block there is. Both containers are removed at the end.

What has no meaning is made equal before: ids of entities and scores, blocks and items by their
names, the order of what Java takes out of hash maps, how many packets move an entity to its place
or set the scores.
`tests/compare/known.rs` lists what is meant to differ, with the reason. Everything else is a
finding: the Java source of the pin decides who is right. Three examples of each kind are printed,
`--all` prints all of them, and `--bedrock=26.40` compares what an older client gets.

The players use Bedrock 26.66 unless told otherwise. The Java Geyser gives every item a custom name on
26.70 and newer, which is a mistake that Geyserite doesn't copy (see `registry/populator/item.rs`), so
there every packet with an item differs.

The packets are only kept in memory and the players are made up, see
[what a trace may contain](../crates/geyserite-debug/README.md#what-a-trace-may-contain). The report has
values of single fields, so don't commit it.

| Variable | Description |
|----------|-------------|
| `GEYSERITE_BIN` | Another binary of the proxy instead of the one of this checkout |
| `GEYSERITE_LIVE_KEEP_PAPER` | Lets both servers run at the end and uses the Paper server again |
| `GEYSERITE_COMPARE_PAPER_NAME`, `GEYSERITE_COMPARE_JAVA_NAME` | Other names for the containers |
| `GEYSERITE_COMPARE_PAPER_PORT`, `GEYSERITE_COMPARE_RCON_PORT` | The ports of the Paper server, 25582 and 25583 |

## Clients and servers that misbehave

These need no Docker, only the proxy and a small Java server of their own:

```bash
cargo test -p geyserite-test-harness --test hostile -- --test-threads=1   # about ten minutes
cargo test -p geyserite-test-harness --test decoding                      # random bytes for every packet
cargo test -p geyserite-core --lib robustness                             # nonsense for every translator
```

Clients vanish in every phase of the login, send packets in the wrong phase, flood the proxy and
open thousands of connections. Servers hang, close, kick and send garbage in every state. Somebody
else plays all the time and must not notice, and memory and open files must not grow.

| Variable | Description |
|----------|-------------|
| `GEYSERITE_HOSTILE_SECONDS` | How long players come and go, 60 |
| `GEYSERITE_FUZZ_ROUNDS` | How many inputs each packet gets |
| `GEYSERITE_FUZZ_SEED` | Which inputs those are |

## Floodgate

```bash
bun test tests/floodgate.test.ts
```

Proves that a login over Floodgate reaches the plugin on a real Paper server. It needs Docker, Go and
`/dev/shm`, so it is skipped on macOS. It starts the proxy and the server itself.

## Playing by hand

```bash
bun run docker:up       # Paper on port 25565, or bun run paper:start without Docker
bun run geyserite:run   # the proxy on port 19132, with fixtures/config/test-config.yml
bun run docker:logs
bun run docker:down
```

## On GitHub

`.github/workflows/e2e.yml` runs the scenarios and the Floodgate proof for every pull request and every
push to main. The unit tests are in `ci.yml`.
