# Geyserite E2E Tests

End-to-end tests for the Geyserite Bedrock→Java proxy.

## Whole sessions on a real server

One command proves without a human that players can really play. Clients in Rust join a Paper server
through the proxy, over RakNet and NetherNet, and check everything they receive:

```bash
cargo test -p geyserite-test-harness --test live                  # all scenarios, about six minutes
cargo test -p geyserite-test-harness --test live -- chest horse   # only those with these in their names
cargo test -p geyserite-test-harness --test live -- load          # twenty players for three minutes
cargo test -p geyserite-test-harness --test live -- --list
```

It needs Docker and nothing else. It builds the proxy, starts it on free ports, and starts the
Paper server as the container `geyserite-e2e-paper` (`paper-live` in `docker-compose.yml`), which it
removes at the end. The logins are not checked, so nobody needs a Microsoft account.

The server has Floodgate and a small plugin of our own (`e2e/live`), for what no command can do. The
console tells it with `/e2e` what to show to a player, and `/e2e answers` says what came back.

| Scenarios | What they prove |
|-----------|-----------------|
| `join::` | Joining over both transports, leaving, joining again at once and ten times in a row, resource packs, a client that vanishes |
| `configuration::` | What comes before the game: resource packs of the Java server, its code of conduct, a dialog |
| `versions::` | A client of every supported version of the game does everything once: chunks, a chest, breaking and placing, walking, chat, the scoreboard, being kicked. Blocks, items and mobs its version lacks are something else for it. Clients that are too old or too new read which versions work |
| `players::` | Several players see each other with skin, name, equipment and movement. Abilities, operator level, inventory, health and position belong to the right one |
| `world::` | Chunks, block changes, breaking and placing, a chest, death and respawn, the Nether and the End, long teleports, another view distance while playing |
| `blocks::` | Every block state of the Java version is the block of the mappings, in chunks and as a single change, with water in the second layer. Block entities have the data upstream sends |
| `catalog::` | Every item is the item of the mappings and is unchanged on the server after it was moved, also with components. Creative menu, pick block, dropping and deleting |
| `texts::` | Writing and signing a book, long pages, signs on both sides, turning pages at a lectern |
| `builder::` | What an operator sets in command blocks and structure blocks |
| `entities::` | Mobs, dropped items, item frames, armor stands, riding a horse, trading with a villager |
| `movement::` | Players with a body that fall, walk, climb, swim, glide and sneak: explosions, quick teleports, a client that never confirms one, beds, blocks with another shape on Java, emotes, pistons, riptide, and a server that turns them. The server never puts them back |
| `fighting::` | A shield stops hits until an axe disables it. Snowballs, eggs, ender pearls, potions and experience bottles are thrown |
| `digging::` | Blocks break as fast as on Java with effects and below water, others see the cracks, and a client that is too fast gets the block back |
| `vehicles::` | Riding a horse, boat, pig, minecart, happy ghast, nautilus and camel, dashes, getting off, a boat that breaks, a vehicle on a vehicle, teleports while riding |
| `workstations::` | Anvil, smithing table, brewing stand, beacon, stonecutter, cartography table, loom, enchanting table, grindstone, trades: what the client may take, what the server has afterwards |
| `items::` | Moving, splitting and dropping stacks, armor and offhand, crafting while the recipes are loaded again, crossbows, buckets and boats that go where the player clicks, where a lodestone compass points to |
| `looks::` | Every type of entity in all its variants, almost a thousand, has the identifier, size, metadata, properties and equipment that the original Geyser sends, and disappears when it is removed |
| `events::` | The same for what happens to them: hurt, death, love, taming, totems, equipment, effects, riding, and what mobs do on their own |
| `adventures::` | Going home from the End through its portal, fishing for a villager and a fish, a dragon that flies, is hit on its parts and dies, looking through the eyes of a cow, invisible interaction entities |
| `talk::` | Chat, commands, dialogs that are answered as forms, a transfer to another server |
| `forms::` | Statistics, advancements, settings and game rules on every page, forms and packets of a plugin through Floodgate |
| `load::` | Twenty players join, walk, build and leave all the time. Nobody gets stuck and the memory does not grow. Only runs if it is named |
| `tall::` | With `--tall`, see [Tall worlds](#tall-worlds) |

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
| `GEYSERITE_LIVE_PAPER_CPUS` | How many processors the Paper server may use, 4 |
| `GEYSERITE_LIVE_PAPER_RUNS` | Somebody else has started this Paper server, so it is only waited for |
| `GEYSERITE_LIVE_LOAD_SECONDS` | How long the twenty players play, 180 |
| `GEYSERITE_LIVE_RECORD` | Writes what `looks::` and `events::` see into their files instead of comparing it |
| `GEYSERITE_LIVE_SCENE` | Only the scenes of `events::` with this in what they summon, such as `warden` |
| `GEYSERITE_LIVE_CLIENT_LOG` | What the clients log, such as `bedrock_protocol_rs=debug` |
| `RUST_LOG` | What the proxy logs. Its log is in `target/tmp/proxy.log`, that of the second one of `forms::` in `second-proxy.log` |

What `looks::` and `events::` expect is in `looks.txt` and `events.txt` next to them. It comes from the
original Geyser, never from ours. To add an entity, write the line that summons it, and record it with
the [build of Geyser](https://download.geysermc.org/v2/projects/geyser/versions/2.13.0/builds/1354/downloads/standalone)
that belongs to the ported commit:

```bash
GEYSER_JAR=<Geyser-Standalone.jar> GEYSERITE_BIN=e2e/network/java-geyser.sh GEYSERITE_LIVE_RECORD=1 \
  cargo test -p geyserite-test-harness --test live -- looks events
```

The clients are in `crates/geyserite-test-harness/src/client`, the scenarios in `tests/live` next to it.

### A network of servers

The same clients play on a network, with the proxy in front of Velocity or Gate, and two Paper
servers behind that which have as little in common as possible: game mode, view distance, resource
pack, data pack, dimensions, biomes, the ground.

```bash
cargo test -p geyserite-test-harness --test network                                # behind Velocity
GEYSERITE_NETWORK_FRONT=gate cargo test -p geyserite-test-harness --test network   # behind Gate
cargo test -p geyserite-test-harness --test network -- switch::                    # only some
```

| Scenarios | What they prove |
|-----------|-----------------|
| `switch::` | Players change the server while they ride, are dead, have a chest or a form open, load chunks, or are in any dimension, quickly and thirty times in a row. Nothing of the old server stays |
| `players::` | Floodgate brings the account and the address of the player to both servers, and refuses a wrong key. Eight players switch at the same time and see each other |
| `messages::` | The plugin messages of Floodgate and of the proxy arrive on both sides, before and after a switch |
| `failures::` | A kick, or a server or the proxy going down, leads to the other server or to a reason that the player can read. Afterwards everybody can join again |

They need Docker and a JDK 25 or newer, which compiles a small plugin for the servers.

Floodgate 2.2.5 on Velocity loses a login now and then, mostly while Velocity is new: it closes the connection or never
answers, and says why nowhere. The scenarios join again if the log of Velocity proves that, and say so. If one fails,
that log is next to the one of the proxy.

Gate v0.84.17, the newest one, does not pass yet: it refuses Java 26.4.1, says nothing when a server
that somebody switches to is not there, and passes the answer to a resource pack on twice, for which
Paper kicks. CI only plays behind Velocity until a release has all three fixed.

The containers are called `geyserite-proxy-*` (`e2e/network/docker-compose.yml`). All of Floodgate's
keys are made for the run and deleted afterwards. The players come through a load balancer that says
who they are with the PROXY protocol v2, and the proxy says the same to Velocity and Gate. Nothing is
sent to Mojang or to the servers of GeyserMC, so the upload of skins, which needs a checked Xbox
login, is not part of this.

| Variable | Description |
|----------|-------------|
| `GEYSERITE_NETWORK_FRONT` | `velocity` or `gate` |
| `GEYSERITE_NETWORK_GATE_IMAGE` | The image of Gate |
| `GEYSERITE_NETWORK_PAPER_CPUS` | How many processors each Paper server may use, 3 |
| `GEYSER_JAR` | With `GEYSERITE_BIN=e2e/network/java-geyser.sh`, the jar of the Java Geyser, which then plays instead of ours. A scenario that fails there, too, asks for more than the original does |
| `GEYSERITE_BIN`, `GEYSERITE_LIVE_KEEP_PAPER` | As above. The second one keeps the whole network |

### Servers with the plugins

The same clients join Paper, Folia, Velocity and Fabric servers that have the [plugins](../plugins/README.md), with Floodgate and without:

```bash
cargo build -p geyserite-standalone
tools/plugins.sh                           # all of them
tools/plugins.sh paper velocity-floodgate  # only some
```

Each server gets nothing but its jars, and the program put there by hand. Bedrock players join over NetherNet and RakNet, and the server has to
know who they are, and their address with Floodgate. They come back after a crash of the program, `/geyserite restart` and `/reload`, and use the command
as a player and as an operator. In the end the server stops or is killed, and the port has to be free again.

The servers run here and not in containers, as the plugins and their program depend on the system. They need Java 25 and about 1.5 GB of memory each.
`e2e/plugins/servers.txt` has their versions, and they are downloaded once, into `target/plugins/servers`. While they run they can't find any
other host. The logs are in `target/tmp/plugins`.

| Variable | Description |
|----------|-------------|
| `GEYSERITE_PLUGINS_AT_ONCE` | How many servers run at the same time, 3 |
| `GEYSERITE_PLUGINS_ADDRESS` | The address of this machine that players use, if a VPN has the default one |
| `GEYSERITE_PLUGINS_SERVERS` | Another place for the downloads |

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
26.70 and newer, which is a mistake that Geyserite doesn't copy (see `registry/populator/item_table.rs`), so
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

After each test, and after each scenario of `--test live`, everybody leaves, and the proxy must know of nobody
within ten seconds. The tests ask it with `geyser list` on its console. Their proxy is also built with the
feature `deadlock-detection`: if threads wait for each other for ever, it ends and says where each of them is.
A release can't have that feature, so `--release` tests without it. A program of your own in `GEYSERITE_BIN` is tested as it is: build
it with `--features deadlock-detection`, as the workflows do.
`bun run locks` in `tools/port-analyzer` finds most of these mistakes without running anything.

| Variable | Description |
|----------|-------------|
| `GEYSERITE_HOSTILE_SECONDS` | How long players come and go, 60 |
| `GEYSERITE_FUZZ_ROUNDS` | How many inputs each packet gets |
| `GEYSERITE_FUZZ_SEED` | Which inputs those are |

## Far away from 0/0

```bash
cargo test -p geyserite-test-harness --test far   # some seconds
```

The same client plays the same game at x = 1,000,000 twice, without and with `extras.fix-distance-jitter`, on the small Java server.
Both times it has to see the same blocks and entities, and the server has to get the same positions. It walks over the border where its
0/0 moves. Needs no Docker.

## Tall worlds

```bash
cargo test -p geyserite-test-harness --test far            # some seconds, with the test above
cargo test -p geyserite-test-harness --test live -- --tall # two minutes, needs Docker
```

With `extras.show-tall-worlds`, on servers whose overworld goes from -64 to 1968. The first one compares the small Java server at the
ground with the same game at the top, and lets somebody fall down for a kilometer. The second one starts another Paper server with a data
pack, `fixtures/tall`: building and a chest at the top with two players, flying up and falling down through the whole world, riding over
the border where the client gets other heights, teleports, death, the nether above its roof, and joining again at the top. With
`GEYSER_EXTRAS_FIX_DISTANCE_JITTER=true` in the environment both options are on. `GEYSERITE_TALL_PAPER_NAME`, `GEYSERITE_TALL_PAPER_PORT`
and `GEYSERITE_TALL_RCON_PORT` are for this server what the variables of the live scenarios are for theirs, with the ports 25584 and 25585.

The client is not a real one, so none of this proves how it looks.

## Floodgate

```bash
bun test tests/floodgate.test.ts
```

Proves that a login over Floodgate reaches the plugin on a real Paper server. It needs Docker, Go and
`/dev/shm`, so it is skipped on macOS. It starts the proxy and the server itself.

## Against the NetherNet of the original

`nethernet-interop` joins with the client of [CloudburstMC/Network](https://github.com/CloudburstMC/Network), the
library that Geyser uses. It needs Docker and a clone of that repository, the head of `run.sh` has the arguments.

## Playing by hand

```bash
bun run docker:up       # Paper on port 25565
bun run geyserite:run   # the proxy on port 19132, with fixtures/config/test-config.yml
bun run docker:logs
bun run docker:down
```

## On GitHub

`.github/workflows/e2e.yml` runs the scenarios on one server and behind Velocity, and the Floodgate proof, with the proxy that they
build. It is a part of `ci.yml`, for every pull request and every push to main that changes more than documentation.
Started by hand it also runs `load`.

`.github/workflows/hostile.yml` runs the clients and servers that misbehave. It only starts by hand.
