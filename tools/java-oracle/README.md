# Java oracle

Runs the original Java classes and our Rust code with the same input and compares what comes out.

```bash
cd tools/java-oracle
bun install
bun run oracle                  # everything
bun run oracle items --many 10  # one topic, with ten times as many random questions
bun run oracle packets --seed 7 # other random questions
```

It needs Java 26 or newer and Rust. The first run downloads the build of Geyser named in `geyser.json` and checks its
checksum. Nothing is started: no server, no network, no Mojang files. The registries of Geyser are loaded and one session
per Bedrock version is made, whose packets are kept instead of sent.

| Topic | Question | Answer |
| --- | --- | --- |
| `texts` | random text components, texts with formatting codes | what `MessageTranslator` makes of them |
| `items` | every item, and every data component with random values, for each Bedrock version | the Bedrock item of `ItemTranslator` |
| `blocks` | every state of every Java block | its number in each Bedrock version, collision, outline, water, interaction |
| `entities` | every entity with random values of all its metadata, and all entity events | the Bedrock packets |
| `effects` | every sound, every particle, every level event | the Bedrock packets |
| `packets` | every packet of the game with random values, next to a few entities | the packets to Bedrock and to the Java server |
| `client` | every packet of the client with random values, clicks in the inventory, somebody who walks | the same |
| `world` | a login, chunks with every block state, all block entities, walking against blocks, digging and placing, other dimensions | the same |
| `slots` | every slot of every window | its number and container in Bedrock, and back |
| `bedrock-codec` | random packets of every Bedrock version, written by Cloudburst, and its type maps | our codec reads them and writes the same bytes, and has the same ids |
| `java-codec` | random packets, components and metadata, written by MCProtocolLib | the same for our Java codec |
| `links` | chosen and random texts, and every character of Unicode | if `java.net.URI` of the JDK accepts them |

## What is covered

Java also notes which of its methods ran for an answer. `bun run oracle` writes the classes to
`tools/port-analyzer/data/oracle.json`, in the format of the port analyzer. A class is `compared, partly` if some of its
methods did not run, or if something about it differs.

## Without Java

`--store` keeps the answers in the repository, so `cargo test` compares them everywhere. They are in
`crates/geyserite-core/tests/oracle/`, `crates/bedrock-protocol-rs/tests/fixtures/` and
`crates/geyserite-protocol-java/tests/data/`. Nothing is from a player. What is from
the game is what Geyser publishes, as in `resources/`.

## After the pin moves

1. Put the new build into `geyser.json`: its `git.properties` must name the commit of the pin.
2. `bun run oracle --store`. Where it does not compile, Java has renamed something in `Oracle.java`.
3. What differs now is what is left to port.

## When something differs

A failing test groups what is alike and shows the shortest example of each group. The whole list is in
`target/oracle/<topic>.txt`. Java is right, unless the difference is meant and listed with its reason in
`crates/geyserite-core/tests/oracle/known.tsv`. Each line there also names the packet or field that may differ, and
everything else in the same answer still has to be equal. Its number and checksum are those of the stored answers that
differ, so another difference in the same place is seen, and so is a line that nothing needs any more. The failing test
says the new ones.

A type of packet that never has an answer isn't compared at all. `silent.tsv` next to it lists these with the reason, and a
test fails if there is another one.

Packets are compared by their bytes. Where these have another order, they are read, and only the entries of maps may have
another one: `UNORDERED` in `canonical.rs` names the few lists that are a map in Java.

Not compared: questions that Java answers with an exception, and numbers that Java makes up. The first line of a report
says how many these are. Each scene runs four times in Java, and
a number that changes has dots instead of digits.

The two codec topics read what Java wrote and write it again. A number that Java rounds while it writes is round already,
so they can't see if we round it in another way. Only the other topics do, as there each side has the exact number.
