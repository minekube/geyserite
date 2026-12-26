# A test with the real client, step by step

For what no other test shows: whether the game accepts it, and how it looks. Only if the user asks for it. Never sign
in with somebody's account, and never record a login, without their word for exactly that.

## Prepare

1. **Everything below is green:** unit tests, oracle, `--test live` for this area. The real client is slow, don't look for bugs
   with it that a scenario can find.
2. **Freeze the program.** Build it once, copy the binary to a name with its commit, and test only that. Others go on
   committing meanwhile, and a result without a commit is worth nothing. A build with `CARGO_PROFILE_RELEASE_LTO=off` is enough.
3. **A server of its own:** Paper of the target version, `online-mode=false`, RCON on, a flat world, creative mode. Geyserite
   with `auth-type: offline` and `RUST_LOG=info,geyserite_core=debug`, its log in a file.
4. **The client:** the game in an Android emulator, or a phone in the same network. The emulator reaches the computer at
   `10.0.2.2`, which has to be in `bedrock.signaling.advertise-addresses`. One person or agent uses it at a time.

## One round

1. Join with a link: `adb shell am start -a android.intent.action.VIEW -d "'minecraft://connect?serverUrl=10.0.2.2&serverPort=19132'"`.
2. Wait for the log and not for seconds: first `RequestNetworkSettings`, in the world `SetLocalPlayerAsInitialized`.
3. Prepare the scene over RCON: clear the inventory, set the time, summon one thing.
4. **Do one thing, then look at the picture** (`adb exec-out screencap -p > step.png`) and at the server: does it have the
   item, block or position that the client shows? One of the two alone is half a proof.
5. Read the log after each step. `PacketViolationWarning` means that the client could not read a packet, and names it.
6. In every session once: leave and join again at once, walk over some chunk borders, change the dimension, die, open a chest
   and drag a stack, chat. Then 10 minutes of normal play.

## If the client leaves or shows something wrong

1. **Ask Java first.** The same scene with the Geyser build that `tools/java-oracle/geyser.json` names. Clients that leave with
   custom biomes were not our bug: Java loses them, too.
2. **Find the packet by leaving things out.** Hold back one type of packet after the other, locally and never committed, until
   the client stays. Then let them through again, one at a time. The one that ends it is the one.
3. **Let Cloudburst read our bytes.** What its codec can't read or reads differently, the client can't either. If it reads
   all, the values are wrong and not the format.
4. If nothing arrives at all, it is the transport: [wire debugging](real-client-wire-debugging.md).
5. Fix the cause, and write a test that needs no real client.

## Things that only the real client told us

- It shows help for the parameters only of commands that come after `help` in the list, so `help` has to be the first.
- After a large packet it stalled, because its MTU became smaller during the handshake and we kept the first one.
- It stays on the loading screen at a spawn if the flags of the player don't come again. Java doesn't send them there, it is
  one of the known differences.

## Afterwards

Report the commit, the version of the game, the transport, and for each point: seen, not seen, or not tried. Raise the
classes in `tools/port-analyzer/data/coverage.json` to `real client`, or `real client, partly`. Delete the pictures and logs
if they show names or addresses. End only what you started, by its process id.
