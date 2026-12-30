# The plugins

Geyserite as a plugin for **Paper**, **Folia**, **Velocity** and **Fabric** servers. There is nothing to set up:

1. Download the jar for your server from the [latest release](https://github.com/minekube/geyserite/releases/latest) and put it into the folder:

   | Server | Jar | Folder | Runs on |
   | --- | --- | --- | --- |
   | Paper and Folia | `geyserite-paper.jar` | `plugins` | 1.20.6 and newer |
   | Velocity | `geyserite-velocity.jar` | `plugins` | 3.4 and newer |
   | Fabric | `geyserite-fabric.jar`, and [Fabric API](https://modrinth.com/mod/fabric-api) | `mods` | 26.4.1 and newer, dedicated servers |

2. Start the server.
3. Open port 19132 for **TCP and UDP**. Bedrock players add the server by its address.

Geyserite speaks Java 26.4.1. An older server needs [ViaVersion](https://github.com/ViaVersion/ViaVersion), a newer one ViaBackwards as well. On a
network, install it on Velocity and not on the servers behind it. For BungeeCord there is no plugin, start [the program](running.md) next to it.
[Gate](https://gate.minekube.com/guide/bedrock) needs none, it has Geyserite built in.

## How it works

The jar is small, about 50 KB. It starts the same program that you can also [run on its own](running.md), as a process next to the server, and
connects it to the server. So Bedrock players need no memory of the Java heap, and a crash of one of the two is not a crash of the other. The plugin

- tells the program the address and the port of the server, and connects it to [Floodgate](https://geysermc.org/wiki/floodgate/) if that is installed
- writes its log lines into the log of the server
- says there after the start if a newer version is out. To get it, replace the jar and restart the server
- starts it again if it crashes, with longer and longer pauses. After ten crashes in a row it gives up and says so
- stops it with the server. Nothing stays behind and keeps the port, even if the server is killed or crashes

**The program is downloaded at the first start**, about 35 MB, from the release of the same version on GitHub. The jar has the SHA-256 checksum of
that file in it, and no other file is ever started. It stays in the folder `bin` for the next starts. An update of the jar downloads
the new one and removes the old one.

**Without a connection to GitHub**, the plugin tries it again until it works. You can also download the file yourself and put it into `bin` with the name that
it has there, such as `geyserite-linux-amd64`. `/geyserite restart` starts it at once. The log has the exact address and folder. Behind a proxy, give Java `-Dhttps.proxyHost` and `-Dhttps.proxyPort`.

There are programs for Linux with amd64 and arm64, also for Alpine, Windows with amd64, and macOS with Apple processors.

## Coming from the plugin of Geyser

Stop the server, remove the jar of Geyser, add the one of Geyserite, and start. At its first start it copies `config.yml`, `packs`, `custom_mappings`,
`custom-skulls.yml`, the saved logins and the key that players trust from the folder of Geyser. That folder stays as it is, so the way back is
to swap the jars again. Whoever joined with Geyserite has to log in once more then. Keep Floodgate, and all plugins that use it.

If both are installed, Geyserite doesn't start and says so.

**Two things of Geyser's plugin don't work**, as they need Geyser in the same Java:

- Extensions for Geyser, which are `.jar` files. [What works instead](extensions.md)
- Plugins that use the Java API of Geyser. Those that use the API of Floodgate work, also for forms.

## Settings

The folder is `plugins/Geyserite`, on Velocity `plugins/geyserite`, and on Fabric `config/geyserite`. `config.yml` in it is the one of Geyser.
The address and the port of the Java server in it do nothing here, and with Floodgate `auth-type` doesn't either: the plugin knows them. After a change, use
`/geyserite restart`. Bedrock players have to join again then.

A file `plugin.properties` in the same folder is only needed for two special cases:

```properties
# Another program than the one of this version, such as one that you have built. With / also on Windows
program=/opt/geyserite/geyserite
# Bedrock players join on the port of the Java server
clone-remote-port=true
```

The properties of Geyser that some hosts set, `geyserUdpPort` and `geyserUdpAddress`, or `pluginUdpPort` and `pluginUdpAddress`, work. So do the
[environment variables](running.md) of Geyserite.

The program may use 512 MB in the calculation of its own [limits](running.md#memory), however much the container of the server has. Set the environment variable `GEYSER_MEMORY_LIMIT` for
another value. If Linux runs out of memory, it ends Geyserite before the server.

## The command

| Command | What it does |
| --- | --- |
| `/geyserite` or `/geyserite status` | Whether Bedrock players can join, since when, and how much memory it uses (on Linux) |
| `/geyserite restart` | Starts it again with the config as it is now |
| `/geyserite stop`, `/geyserite start` | Until the next start of the server |
| `/geyserite list`, `version`, `dump`, `connectiontest` and so on | The commands of Geyserite itself. In its console they start with `geyser` |

It works in the console and in the game. Over RCON, only `status` and `help` answer, the rest is in the log. Players need the permission `geyserite.command`. Operators have it on Paper and Folia, and those of level 3 and higher on Fabric,
where it is called `geyserite:command`. On Velocity nobody has it without a plugin for permissions.

## Who the players are

**With Floodgate**, the server sees the real address of each Bedrock player, so bans, limits and plugins work as for Java players.

**Without Floodgate**, players log in with a Java account, and all of them have the address of the server itself, `127.0.0.1`. So **don't ban
Bedrock players by address then**: it would ban all of them. Velocity lets one player with the same address join every 3 seconds (`login-ratelimit`), which can hit
two Bedrock players at once. Paper does the same for 4 seconds (`connection-throttle` in `bukkit.yml`), but only if `server-ip` is set to an address other than
`127.0.0.1`. Floodgate solves all of it.

If your server only takes connections with the PROXY protocol (`proxy-protocol` of Paper, `haproxy-protocol` of Velocity), the plugin sees that and uses it. You
don't have to turn it on for Geyserite, and you shouldn't: everybody who can reach the port could then choose their address.

## If it doesn't start

The reason is in the log, and the server runs on for Java players.

- **"This machine does not let the server start ..."**: the host forbids programs, or the disk doesn't allow them (`noexec`). Ask the host. If programs may
  run in another folder, put the file there and set `program` as above. If they may not run at all, only a separate machine or the plugin of Geyser helps.
- **"Address already in use"**: something else has the port, such as another server on the machine. Choose another `port` under `bedrock` in `config.yml`.
- **Bedrock players can't connect**, though it runs: the port has to be open for TCP and UDP. Try `/geyserite connectiontest <address>`.
- **The server is new**: servers of Minecraft 26.4 start with a whitelist. Add Bedrock players with `/fwhitelist add <name>` of Floodgate.
- **After `/reload`** on Paper, Geyserite works, but Floodgate itself lets nobody join until the server is restarted.

## Memory

What each plugin adds to the same Paper 26.4.1 without players, in MiB:

|  | Geyserite | Geyser |
| --- | ---: | ---: |
| Java heap in use | 0.6 | 66 |
| Other memory of Java | 6.8 | 61.4 |
| The program | 28.6 | - |
| **Together** | **36** | **127.4** |

How we measured: three servers in containers on Linux with arm64, with the jar of Geyserite, with Geyser 2.13.0 build 1359, and with neither. The same flags (`-Xms1g -Xmx1g`,
G1), flat world, 30 seconds after the start. Heap after two full collections, other memory as committed by Java's native memory tracking, the program by its
resident memory. The table has the medians of three rounds, which were at most 2 MB apart. Players need more in both: [the benchmarks](../benchmarks/RESULTS.md) compare the two as programs of their own with up to 100.
