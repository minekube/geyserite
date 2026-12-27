# Telemetry

Geyserite can tell an [OpenTelemetry](https://opentelemetry.io) collector how it is doing. It sends:

- **metrics**, such as how many players are online, how many bytes they need and how much memory is left,
- **a trace for each login**, which shows how long every step took and where it failed,
- **one log record at the end of each session**, with everything that the player used.

It is off until you say where the collector is. Then nothing runs for it, and no connection is made. Java Geyser has nothing like
this.

## Turn it on

Set the address in `config.yml`:

```yaml
telemetry:
  endpoint: "http://127.0.0.1:4318"
  interval: 60
  player-identity: none
```

Or use the environment variables that all programs with OpenTelemetry have. They come before the config:

```bash
OTEL_EXPORTER_OTLP_ENDPOINT=http://127.0.0.1:4318 OTEL_SERVICE_NAME=lobby-proxy geyserite
```

Geyserite speaks OTLP over HTTP with Protocol Buffers (`http/protobuf`), which collectors expect on port 4318. It doesn't speak gRPC,
which is on port 4317.

| Variable | What it does |
| --- | --- |
| `OTEL_EXPORTER_OTLP_ENDPOINT` | The address of the collector. `/v1/metrics`, `/v1/traces` and `/v1/logs` are added to it |
| `OTEL_EXPORTER_OTLP_HEADERS` | Headers for each request, as `name=value,name=value`. This is the place for a token |
| `OTEL_EXPORTER_OTLP_TIMEOUT` | How many milliseconds a request may take. 10000 by default, 60000 at most |
| `OTEL_EXPORTER_OTLP_COMPRESSION` | `gzip` or `none`, which is the default |
| `OTEL_EXPORTER_OTLP_PROTOCOL` | Only `http/protobuf`. With anything else nothing is sent, and a warning says so |
| `OTEL_METRIC_EXPORT_INTERVAL` | How many milliseconds are between two reports, instead of `interval`. 1000 at least |
| `OTEL_METRICS_EXPORTER`, `OTEL_TRACES_EXPORTER`, `OTEL_LOGS_EXPORTER` | `none` turns one of the three off |
| `OTEL_SERVICE_NAME` | The name of this Geyserite, `geyserite` by default |
| `OTEL_RESOURCE_ATTRIBUTES` | More about it, as `name=value,name=value` |
| `OTEL_SDK_DISABLED` | `true` turns everything off |

Each `OTEL_EXPORTER_OTLP_...` also exists for one signal alone, such as `OTEL_EXPORTER_OTLP_TRACES_ENDPOINT`. That address is used as it
is, without `/v1/traces` added. Other variables of OpenTelemetry do nothing, such as those for samplers, certificates and the batch
processors.

`geyser reload` reads the config again, also for this.

## Try it

With Docker, this starts a collector and a dashboard on your machine:

```bash
docker compose -f docs/telemetry/compose.yaml up
```

Then start Geyserite, here with a report every 5 seconds, so that there is something to see soon:

```bash
OTEL_EXPORTER_OTLP_ENDPOINT=http://127.0.0.1:4318 OTEL_METRIC_EXPORT_INTERVAL=5000 geyserite
```

Open <http://127.0.0.1:3000>. The dashboard shows the players, the traffic, joins, login errors and memory, and a table of what each
player used who left. For their names in it, set `player-identity: name`.

Only programs on your machine can reach it, and nobody has to log in. The first start downloads about 1 GB, which needs 3.6 GB on the disk. `docker compose -f
docs/telemetry/compose.yaml down` deletes it with everything it stored. It is there to try things out: for a real server, use a
collector and a storage of your own. The dashboard is `docs/telemetry/dashboard.json`, and can be imported into any Grafana that has
Prometheus, Loki and Tempo.

## Metrics

All counters are sums since the start of Geyserite. For the direction, `receive` is what Geyserite gets and `transmit` is what it sends.
Everything is counted for both sides separately: Bedrock are the clients, Java are the servers.

| Metric | Type | Unit | Labels | What it is |
| --- | --- | --- | --- | --- |
| `geyserite.players` | amount | `{player}` | | Players in the game |
| `geyserite.players.joining` | amount | `{player}` | | Connections that aren't in the game yet |
| `geyserite.clients` | amount | `{player}` | `geyserite.client.version`, `.platform`, `.transport` | Players in the game by what they use |
| `geyserite.joins` | counter | `{player}` | the same three | Players who got into the game |
| `geyserite.joins.failed` | counter | `{player}` | `error.type`, `geyserite.login.step` | Connections that ended before that, by why and in which step |
| `geyserite.disconnects` | counter | `{player}` | `geyserite.disconnect.reason` | Players who left the game, by why |
| `geyserite.session.duration` | histogram | `s` | | How long players stayed |
| `geyserite.login.step.duration` | histogram | `s` | `geyserite.login.step` | How long the steps of a login take |
| `geyserite.server.switches` | counter | `{switch}` | | How often a proxy sent a player to another Java server |
| `geyserite.bedrock.io` | counter | `By` | `network.io.direction` | Batches of Bedrock clients, compressed, without RakNet or NetherNet |
| `geyserite.bedrock.uncompressed.io` | counter | `By` | `network.io.direction` | The same, before compression |
| `geyserite.bedrock.packets` | counter | `{packet}` | `network.io.direction` | Packets of Bedrock clients |
| `geyserite.bedrock.network.io` | counter | `By` | `network.io.direction` | Contents of the UDP datagrams of RakNet and NetherNet, with what is sent again |
| `geyserite.bedrock.network.datagrams` | counter | `{datagram}` | `network.io.direction` | How many of these datagrams there are |
| `geyserite.java.io` | counter | `By` | `network.io.direction` | Contents of the TCP connections to Java servers, compressed |
| `geyserite.java.uncompressed.io` | counter | `By` | `network.io.direction` | The same, before compression |
| `geyserite.java.packets` | counter | `{packet}` | `network.io.direction` | Packets of Java servers |
| `geyserite.client.round_trip` | histogram | `s` | | The way to the clients and back, once for each client and report |
| `geyserite.raknet.resends` | counter | `{datagram}` | | Datagrams of RakNet that were sent again, as the client missed them or didn't confirm them in time |
| `geyserite.raknet.missing` | counter | `{datagram}` | | Datagrams of RakNet clients that never arrived |
| `geyserite.tick.duration` | histogram | `s` | | How long the ticks of the sessions take. A session has 20 in a second |
| `geyserite.translation.duration` | histogram | `s` | | How long it takes to translate a packet of the Java server |
| `geyserite.translation.waiting` | amount | `By` | | What waits to be translated |
| `geyserite.chunks.translated` | counter | `{chunk}` | | Chunks for clients. A slow one doesn't get those that it doesn't need anymore |
| `geyserite.chunks.cached` | amount | `{chunk}` | | Chunks that sessions remember |
| `geyserite.chunks.memory` | amount | `By` | | Memory for their blocks |
| `geyserite.chunks.file` | amount | `By` | | Their blocks that are in the file, as nobody reads them |
| `geyserite.stored.memory` | amount | `By` | | Memory for what else is stored, mostly batches that wait for slow clients |
| `geyserite.stored.file` | amount | `By` | | The same in the file |
| `geyserite.file.size` | amount | `By` | | The length of the file with both. It can have holes |
| `geyserite.entities` | amount | `{entity}` | | Entities that sessions know |
| `geyserite.bedrock.waiting` | amount | `By` | | What waits for the clients |
| `geyserite.bedrock.waiting.packets` | amount | `{packet}` | | The same in packets |
| `geyserite.java.waiting.packets` | amount | `{packet}` | | What waits for the Java servers |
| `process.memory.usage` | amount | `By` | | Memory that the process has |
| `geyserite.memory.peak` | amount | `By` | | The most it ever had |
| `geyserite.memory.limit` | amount | `By` | | What it may have, usually as the limit of its container. Missing without a limit |
| `geyserite.memory.limited` | amount | `By` | | What counts for that limit |
| `process.cpu.time` | counter | `s` | | Time of the processor since the start |
| `geyserite.telemetry.lost` | counter | `{record}` | `signal` | Logins and ends of sessions that the collector never got |
| `geyserite.telemetry.failed` | counter | `{request}` | `signal` | Requests to the collector that failed |

"Amount" is an `UpDownCounter`: it goes up and down, and can be added up for several instances. For `geyserite.memory.limit` and
`geyserite.memory.peak` that sum is for all of their containers.

No label has anything about a single player, and nothing that a client or a server can choose. A version that Geyserite doesn't know is
`unknown`. Each combination of labels is stored for weeks, so a label with a name in it would become expensive soon.

In Prometheus, `increase` misses the first one of a new label, such as an error that happened once. The queries of the dashboard don't,
as they subtract the number of before, or 0. That is right because each start of Geyserite has a `service.instance.id` of its own.
When Geyserite ends, Prometheus still shows its last amounts for 5 minutes.

How many bytes are saved by compression is `1 - geyserite.bedrock.io / geyserite.bedrock.uncompressed.io`.

The bytes are the contents of UDP and TCP, without the headers of the network. A hoster counts these, too:

- **Clients:** each datagram has 28 bytes more with IPv4 and 48 with IPv6. So the traffic with IPv4 is
  `geyserite.bedrock.network.io + 28 * geyserite.bedrock.network.datagrams`. For a small datagram that is about a fifth more.
- **Java servers:** the system divides the bytes into packets of TCP by itself. Usually it adds a few percent, and nothing at all is billed if the
  server is on the same machine or in the same network.
- What happens before a RakNet connection exists isn't counted, such as pings for the server list. Neither is the signaling of NetherNet.

## The trace of a login

It is a span `login` with one for each step below it: `bedrock_handshake`, `resource_packs`, `authentication`, `java_connect`,
`java_login`, `configuration`, `first_chunk` and `client_ready`. Each step begins when the one before it ends. With a Microsoft login,
`authentication` has the time in it that the player needs for their browser.

If the login fails, the step it was in has `error.type` with one of the reasons below. Whoever leaves before they say who they are is
only in `geyserite.joins.failed`, so nobody can fill the storage of traces by opening connections.

There are no spans for packets.

## The record of a session

When a player leaves, one log record with the name `geyserite.session.end` is sent. It has the trace id of the login. It is no span,
because a span is only sent when it ends, and most programs that store traces expect that within seconds and not after hours.

| Attribute | What it is |
| --- | --- |
| `geyserite.session.duration` | How many seconds it was |
| `geyserite.session.joined` | Whether they got into the game |
| `geyserite.disconnect.reason` | One of the reasons below |
| `geyserite.client.version`, `.platform`, `.transport` | Such as `26.44`, `Android` and `raknet` or `nethernet` |
| `server.address`, `server.port` | The Java server, as it is in the config or as an extension has set it. Always there, also with `player-identity: none` |
| `geyserite.bedrock.received`, `.sent` | Bytes of the client, compressed |
| `geyserite.bedrock.received.uncompressed`, `.sent.uncompressed` | The same, before compression |
| `geyserite.bedrock.received.packets`, `.sent.packets` | Packets of the client |
| `geyserite.bedrock.network.received`, `.sent` | Bytes with what RakNet or NetherNet adds, as in `geyserite.bedrock.network.io` |
| `geyserite.java.received`, `.sent`, and both with `.uncompressed` and `.packets` | The same for the Java server |
| `geyserite.bedrock.network.received.datagrams`, `.sent.datagrams` | How many UDP datagrams these were |
| `geyserite.raknet.resent`, `.missing` | Datagrams of RakNet, 0 with NetherNet |
| `geyserite.chunks.translated` | Chunks |
| `geyserite.server.switches` | How often a proxy sent them to another server |

The log of Geyserite has a short form in the line of each disconnect, also without a collector:
`(after 0:42:10, Bedrock: 38.2 MiB sent, 2.1 MiB received, Java: 1.9 MiB sent, 41.0 MiB received)`.

### Reasons

`client_left`, `client_timed_out`, `client_too_slow`, `client_error`, `login_timed_out`, `unsupported_version`, `invalid_account`,
`already_logged_in`, `resource_packs`, `login_declined`, `authentication_failed`, `authentication_mismatch`, `server_unreachable`,
`kicked_by_server`, `server_closed`, `server_timed_out`, `server_error`, `transferred`, `extension`, `shutdown`, `internal_error` and
`other`. Only the first one counts, as it causes the others. The text that the player saw is never sent, as anything can be in it.

## Who the players are

Nothing that is sent tells who a player is: no name, UUID, XUID, address, chat or token. One setting, `player-identity`, adds something to the
record of each session:

- `uuid`: `geyserite.player.uuid`, the UUID on the Java server. **With Floodgate it has the XUID in it**: the UUID of a player without a linked
  Java account is `00000000-0000-0000-` and then the XUID in hexadecimal digits, so everybody who sees it can tell the Xbox account.
- `name`: `geyserite.player.name`, the name of the Xbox account, at most 32 characters.

Metrics and traces never have either of them. These are personal data in many countries, so think about how long your storage keeps them.

What each record always has is the address of the Java server, `server.address` and `server.port`. That is no player, but it may be a name
from inside your network.

The log never has the headers for the collector or its address, only that it can't be reached.

## If the collector is slow or gone

Players don't notice. A single task sends everything, and nothing waits for it. The metrics are sums, so a report that is lost is made up
for by the next one. What a collector takes but rejects, with `partial_success` in its answer, counts as lost and is a warning in the log. At
most 512 logins and 512 ends of sessions wait for a collector. If there are more, the oldest ones are lost and
`geyserite.telemetry.lost` counts them. The log says it once when a signal fails and once when it works again.

When Geyserite ends, it sends the rest and waits up to 2 seconds for that.

## What it costs

Measured with the release build on macOS (ARM), and in the test `a_player_needs_little`:

- **The program** is 183 KiB larger, which is 0.5 %, also when telemetry is off.
- **Off:** each player needs 184 bytes for the counters, as the line of their disconnect has these numbers, too. Nothing else runs.
- **On:** 31 KB once, with the HTTP client and its certificates, and 259 bytes for each player. A report with 100 players is 8 KB large
  without gzip, and needs 37 KB for a moment. At rest, the memory of the process was the same within what it differs from start to start.

The memory of the whole process with many players wasn't compared yet, neither was the size on Linux.

## Why Geyserite writes the messages itself

The official crates `opentelemetry`, `opentelemetry_sdk` and `opentelemetry-otlp` 0.33 were built into the same program, with one of each
instrument, over HTTP and without gRPC:

| | Geyserite's own | Official crates |
| --- | --- | --- |
| Growth of the program | 183 KiB | 3.4 MiB more |
| New crates | none | 13 |
| Threads | none, a task of the runtime | one for each of the three signals |

Most of these 3.4 MiB is probably their HTTP client, a second version of `reqwest` with another TLS library. They can also take the client of
Geyserite, which wasn't measured. The other reasons stay: they need the threads, and they would keep their own numbers for each
combination of labels, although the sessions have them already. What Geyserite writes itself are the messages, which are stable and about 200
lines. Its tests read them with the official `opentelemetry-proto`.
