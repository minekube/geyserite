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
| `world::` | Chunks, block changes, breaking and placing, a chest, death and respawn, the Nether and the End, long teleports |
| `entities::` | Mobs, dropped items, item frames, armor stands, riding a horse, trading with a villager |
| `looks::` | Every type of entity in all its variants, almost a thousand, has the identifier, size, metadata, properties and equipment that the original Geyser sends, and disappears when it is removed |
| `events::` | The same for what happens to them: hurt, death, love, taming, totems, equipment, effects, riding, and what mobs do on their own |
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
| `GEYSERITE_LIVE_PAPER_NAME` | The container of the Paper server, `geyserite-e2e-paper` |
| `GEYSERITE_LIVE_PAPER_PORT`, `GEYSERITE_LIVE_RCON_PORT` | The ports of the Paper server, 25580 and 25581 |
| `GEYSERITE_LIVE_LOAD_SECONDS` | How long the twenty players play, 180 |
| `GEYSERITE_LIVE_SERVER` | The address of another proxy in front of the same Paper server, where the clients join instead |
| `GEYSERITE_LIVE_RECORD` | Writes what `looks::` and `events::` see into their files instead of comparing it |
| `GEYSERITE_LIVE_SCENE` | Only the scenes of `events::` with this in what they summon, such as `warden` |
| `GEYSERITE_LIVE_CLIENT_LOG` | What the clients log, such as `bedrock_protocol_rs=debug` |
| `RUST_LOG` | What the proxy logs. Its log is in `target/tmp/proxy.log` |

What `looks::` and `events::` expect is in `looks.txt` and `events.txt` next to them. It comes from the
original Geyser, never from ours. To add an entity, write the line that summons it, start the
[build of Geyser](https://download.geysermc.org/v2/projects/geyser/versions/2.13.0/builds/1354/downloads/standalone)
that belongs to the ported commit with `auth-type: offline`, `validate-bedrock-login: false` and the
port of the Paper server, and record it:

```bash
GEYSERITE_LIVE_SERVER=127.0.0.1:19132 GEYSERITE_LIVE_RECORD=1 \
  cargo test -p geyserite-test-harness --test live -- looks events
```

The clients are in `crates/geyserite-test-harness/src/client`, the scenarios in `tests/live` next to it.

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
