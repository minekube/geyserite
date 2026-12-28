# Looking into a running Geyserite

The running binary can tell where its processor time and its memory go, without a rebuild. Type into its console:

| Command | Result |
| --- | --- |
| `geyser profile stats` | Memory, processor time, sessions, cached chunks, entities, waiting packets and the duration of the ticks |
| `geyser profile heap` | What is allocated right now, as a file for the `pprof` tool |
| `geyser profile cpu 30` | What ran in the next 30 seconds, as a file for the `pprof` tool |

On Windows only `stats` works. The files are written to the folder `profiles` where Geyserite is started. Players can not run the command.

To see one as a flame graph, copy it to a computer with [Go](https://go.dev/dl/) and run this. It opens the browser, and the flame graph is in the menu View:

```bash
go tool pprof -http=: cpu-1790000000.pb
```

The published programs for Linux and the image come without the names of the functions. Put the `.debug` file of the same release next to
the program, or profiles only show addresses.

With the environment variable `GEYSER_PROFILING_PORT=6060`, the same is available over HTTP at `127.0.0.1`, never at another address: `/stats`, `/heap.txt` and `/cpu.txt?seconds=30` with the functions as text, and `/heap.pb` and `/cpu.pb?seconds=30` for `pprof`. It can also fetch them itself: `go tool pprof -http=: http://127.0.0.1:6060/heap.pb`. A recording takes up to 600 seconds. In Kubernetes, reach it with `kubectl port-forward`. The image has no shell. With Docker, start another container in the same network, such as `docker run --rm --network container:geyserite curlimages/curl http://127.0.0.1:6060/stats`.

The results name functions and count things. They contain no names, addresses or tokens of players.

To measure a change without a client, `cargo bench -p geyserite-core --bench session_load` runs real sessions with chunks, 120 moving mobs, block updates, a sidebar and player input. Its options are `-- --sessions 10 --mobs 120 --seconds 10`, and `--groups` puts 1 to 10 players at a time in the same world instead of all of them. `--profile` also shows which functions took the processor time.

## How far does a login get?

For one run, Geyserite can write down which steps of a login on the Java server happened, without anything about the player. Pass an explicit new filename. The artifact
is created in Geyserite's current directory; directories, absolute paths, `.`/`..`, and every
other parent component are rejected so CLI input cannot traverse a symlinked parent.

```bash
./target/release/geyserite --config config.yml \
  --downstream-lifecycle-diagnostic downstream-lifecycle.jsonl
```

The path must not already exist. Geyserite creates it with mode `0600`, writes each record and
syncs it before continuing, and stops after 256 records or 16 KiB. This option is intentionally
standalone-only and test-only; it is not read from an environment variable or saved in `config.yml`.

Each JSONL line has exactly this fixed schema:

```json
{"schema_version":1,"sequence":1,"event":"tcp_connected"}
```

`event` is a closed enum: `tcp_connected`, `tcp_connect_failed`, `handshake_queued`,
`login_hello_queued`, `login_compression_seen`, `login_finished_seen`, `login_ack_queued`,
`config_entered`, `client_info_queued`, `known_packs_seen`, `known_packs_response_queued`,
`finish_config_seen`, `finish_config_ack_queued`, `game_entered`, `game_login_seen`,
`start_game_queued`, `bedrock_command_request_ingress`, `bedrock_command_request_decoded`,
`java_chat_command_queued`, `java_chat_command_written`, `downstream_send_failed`,
`downstream_receive_failed`, or `downstream_closed`. `sequence` is global to the artifact and preserves the mutex-serialized
record order across tasks. The artifact intentionally contains no timestamps, error text, packet
IDs or names, addresses, identities, names, UUIDs, XUIDs, locales, or payloads.
An event ending in `_seen` means the corresponding lifecycle packet was decoded successfully.
