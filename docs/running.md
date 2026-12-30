# Running Geyserite

This is about the program on its own. On a server with Paper, Velocity or Fabric, [a plugin](plugins.md) can start and connect it for you,
and [Gate](https://gate.minekube.com/guide/bedrock) has it built in.

The binary needs no other files. The first start writes `config.yml`, in the format of Geyser Standalone. Everything
else is in the folder that Geyserite is started in, wherever the config is, as with Geyser: the cache, locales, logs,
packs, custom mappings and skulls, and the key that players trust. Only the Microsoft logins of `saved-user-logins` are
next to the config. Geyserite also reads those of a Geyser for Java, but whoever joined with Geyserite has to log in once
more if you go back. The first line of the log names both folders. Until December 2026 Geyserite kept everything next to the config.
If there is still something, the log lists what to move. A config of an older Geyser or Geyserite is updated. Set an option for one run with `--bedrock.port=19133` or, in a
container, `GEYSER_BEDROCK_PORT=19133`; `--help` lists the arguments. Commands such as `geyser help` and
`geyser stop` work in the console, and Ctrl+C or SIGTERM stop Geyserite as well. [Windows](#windows) has a few differences.

## How players connect

Bedrock Edition 26.60 and newer connects over NetherNet (WebRTC), which is the default. Open the
Bedrock port, 19132, for **TCP and UDP**: signaling uses TCP, the connection itself UDP. Players add the
server by address and port as before.

Behind a router, Geyserite asks public STUN servers for its public address (`stun-discovery`). If players
reach the server at another address its machine does not have, such as in Docker, or from an Android
emulator (`10.0.2.2`), list that address. STUN is not asked then:

```yaml
bedrock:
  port: 19132
  signaling:
    advertise-addresses: ["203.0.113.7"]
```

Older clients speak RakNet. `transport: both` accepts them as well, and then NetherNet needs a UDP port of
its own, such as `webrtc-port: 19133`. The key players come to trust is kept in `nethernet/identity.pem` in the
folder that Geyserite is started in. Keep that file when you move the server.

A host that routes RakNet or signaling to this machine on another port sets `GEYSER_RAKNET_PORT` or
`GEYSER_SIGNALING_PORT`. Players still use `port`.

With `mode: nxs` or `hybrid` under `signaling`, players find the server through the external signaling service
at `nxs.endpoint`. Geyserite never contacts it in the default mode, `builtin`. To see what NetherNet does, set
`GEYSER_NETHERNET_LOG_LEVEL=DEBUG`.

## Windows

Geyserite runs on Windows 10, Windows Server 2016 and newer, with 64 bits. Put `geyserite.exe` in a folder of its own and start it there: a double click
opens a window with the console. Ctrl+C and closing the window stop it, and players are told. It only needs what comes with Windows.

**Firewall.** At the first start Windows asks whether Geyserite may use the network. If nobody sees the question, such as on a server, allow
it as an administrator:

```powershell
New-NetFirewallRule -DisplayName Geyserite -Direction Inbound -Action Allow -Program C:\geyserite\geyserite.exe
```

**As a service.** Geyserite is a normal program, so `sc.exe create` alone can't start it. [WinSW](https://github.com/winsw/winsw) or
[NSSM](https://nssm.cc) can, and stop it with Ctrl+C. Set the folder of Geyserite as the working directory, and wait at least 15 seconds until it
has stopped. The user of the service needs to be allowed to write to that folder.

**Secrets.** `nethernet\identity.pem`, `saved-auth-chains.json` and everything about an external signaling service can only be read by the user who runs
Geyserite, administrators and Windows itself. So if a service takes over with another user, give that user the files, for example with
`icacls nethernet\identity.pem /grant "NT SERVICE\geyserite:F"`. On a disk that knows no permissions, such as one with FAT32, everybody can read
them, and the log says so. What you put there yourself, such as `key.pem` or `config.yml`, keeps the permissions it has.

**What is different:**

- `geyser profile heap` and `geyser profile cpu` only work on Linux and macOS, and say so. `geyser profile stats` works.
- There are no limits of a container to read. `GEYSER_MEMORY_LIMIT` works, and then only the memory of Geyserite counts.
- `GEYSER_OOM_SCORE_ADJ` and several sockets for RakNet (`GEYSER_LISTEN_COUNT`) are for Linux only.
- `default-locale: system` takes the language that Windows is shown in.

## In a container

```bash
docker build -t geyserite --build-arg GEYSERITE_COMMIT=$(git rev-parse HEAD) .
docker run -d --name geyserite -p 19132:19132/tcp -p 19132:19132/udp -v geyserite:/data \
  -e GEYSER_JAVA_ADDRESS=java.example.com -e GEYSER_BEDROCK_SIGNALING_ADVERTISE_ADDRESSES=203.0.113.7 \
  --read-only --cap-drop ALL --memory 256m geyserite
```

It runs as the user 65532, needs no capabilities and only writes to `/data`, which has to belong to that user (`fsGroup: 65532`
in Kubernetes). Keep that volume: it has the config and the key that players trust. The config can also be a read-only file in
another folder, such as `--config /etc/geyserite/config.yml`. The rest stays in `/data`.

`geyserite --health` succeeds if the Geyserite that runs in the same folder takes players, whatever its config and arguments say.
The image asks with `geyserite-health`, a tiny program that does the same. Starting `geyserite` again takes megabytes from the
memory limit each time. Kubernetes can do without both, as signaling answers `GET /v1/join` with 200 on the Bedrock port:

```yaml
enableServiceLinks: false # Or a Service named "geyser-bedrock" sets GEYSER_BEDROCK_PORT, which Geyserite ignores
containers:
  - name: geyserite
    readinessProbe:
      httpGet: { path: /v1/join, port: 19132 } # With a certificate for signaling also scheme: HTTPS
```

With `mode: nxs` nothing answers there. Use `exec: { command: [geyserite-health] }` then. SIGTERM tells the players that the
server stops, and ends the process after about a second, or after less than ten if an external signaling service does not answer.

On ARM Linux, the program is for kernels with pages of 4 KiB, which nearly all have; `getconf PAGESIZE` tells it. On one with larger
pages, such as that of a Raspberry Pi 5, it ends at once with `Unsupported system page size`. Build it with
`--build-arg AARCH64_UNKNOWN_LINUX_GNU_JEMALLOC_SYS_WITH_LG_PAGE=14` for 16 KiB or `=16` for 64 KiB then, or without Docker with
that as an environment variable.

## Memory

Normally far less than 1 MiB waits for a player. If both their client and their server are hostile, the limits of all queues
together are about 39 MiB over NetherNet and 63 MiB over RakNet. There is one budget for everything that waits for all players, an
eighth of the memory limit, at least 2 MiB:

- What waits for the processor: packets of the servers until they are translated. If there is too much, only the servers of the
  players with the most have to wait. Everybody may have 16 KiB, and one more packet of any size, so nobody waits forever. While
  the memory is short, the budget for that is only a quarter.
- What waits for a client or a server that is slow takes from the same budget, but at least half of it is left for the
  processor. Without room, the servers of those with the most have to wait, and nobody waits for somebody else who is slow. They only
  wait for 5 seconds at a time, or players would lose their connection, so a server that never stops to send can still get above
  the budget. Without a memory limit this kind does not count.
- Messages of clients that are not complete count for the budget as well, but a client can not be told to wait. If they
  alone are more than the budget, the client with the most has to leave, but nobody with at most 512 KiB, which is more than a
  login needs. There are never more than three times as many, 24 MiB with a limit of 64 MiB, and only as many as there is memory
  free, but always the budget. Whoever has been waiting for the longest has to leave then, after all free memory was given back.
  A message that waits for an earlier one or for the rest of it for 30 seconds ends its connection.

Geyserite reads the memory limit of its container. While 75 % of it are in use, it gives everything that is free back to the
system every 10 seconds. Nobody has to leave because of the memory or is kept from joining. The log says when this starts and
ends, and `geyser profile stats` shows it.
Files that the system can read again do not count. Without a limit nothing of this happens.

`GEYSER_MEMORY_LIMIT` takes the place of the container's limit, with a size such as `64m` or `1g`, or `none`. Set it if something
else runs in the same container, as the limit of the container is for both of them. Then only the memory of Geyserite counts.

A program that runs Geyserite as its child and wants the kernel to end Geyserite before itself sets `GEYSER_OOM_SCORE_ADJ`, for
example to `1000`. It is what Geyserite writes to `/proc/self/oom_score_adj` when it starts, from -1000 (never) to 1000 (first).
It has to be more than what the parent has, and Kubernetes gives containers up to 999. Less needs the capability
`CAP_SYS_RESOURCE`. It is off by default, and only a line in the log if it does not work.

## Little memory

If there is a memory limit, blocks of chunks that nobody has read for a while move to a file, as soon as they need more
than 1/16 of the limit. So players far apart from each other need much less memory. There is nothing to set up:

- The file is in the folder for temporary files (`TMPDIR`, usually `/tmp`) if that can be written and is on a disk, otherwise in
  the folder that Geyserite is started in. Nobody else can open it, it has no name, and it is gone when Geyserite ends.
- It gets at most 4 times as large as the memory limit. About 3 KB are written for each different chunk that a player gets.
- If the disk doesn't work, there is one warning and the chunks stay in memory. A full disk is tried again every minute. Nobody else
  waits when a player needs a chunk from a slow disk.

The environment variable `GEYSER_MEMORY_FILE` sets how large the file may get, such as `1g`, and 4 GB at most. It only grows if it is
needed, and never gets more than a quarter of what is free on the disk. Players with slow lines need up to 5 MB each while they
load a world. If the disk of a hoster makes trouble, turn it off with `GEYSER_MEMORY_FILE=false`. Without a memory limit there is
no file. `geyser profile stats` shows how large it is.

## Known problems

- With custom biomes from a mapping, clients of Bedrock 26.45 leave by themselves about 10 seconds after they joined, with the
  word "Block" as the error code. The Java Geyser has the same problem (checked with the real client at its commit `c1372cf`),
  so Geyserite does the same on purpose and has no workaround.
