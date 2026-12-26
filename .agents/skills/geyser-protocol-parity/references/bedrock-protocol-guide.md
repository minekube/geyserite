# bedrock-protocol-rs development guide

The Rust port of CloudburstMC/Protocol. Java has a serializer class for each version in which a packet changed. Here a
packet is one struct that knows its fields in all versions, and most of them need nothing but attributes.

The code has the details, and doesn't get old. Read these before you change a packet:

| File in `crates/` | What it says |
|---|---|
| `bedrock-protocol-macros/src/lib.rs`, the comment at the top | what the derives and their attributes do |
| `bedrock-protocol-rs/src/wire.rs` | how each type is written, all codecs, and the limits for lists and texts |
| `bedrock-protocol-rs/src/codec/packets.rs` | every packet: id, who receives it, and the versions that have it |
| `bedrock-protocol-rs/src/codec/versions.rs` | the versions, and the class of Java that each of them is |
| `bedrock-protocol-rs/src/packet/set_title.rs` | a packet with fields that came later |
| `bedrock-protocol-rs/src/packet/animate.rs` | a packet with a codec of its own for one field |

## The source

`upstream/CloudburstMC/Protocol` is the submodule. Its pin can be older than what we go by: `bun run sync:status` in
`tools/port-analyzer` names the commit that Geyser declares. Read that one with `git show`, and don't check it out.

```bash
cd upstream/CloudburstMC/Protocol
B=bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock
git show <commit>:$B/packet/SetTitlePacket.java
git ls-tree -r --name-only <commit> $B/codec | grep /SetTitleSerializer_
```

Read the packet and **all** its serializers. A newer one often extends an older one and only adds to it, so the last file
alone doesn't have the whole packet. Then look at the `Bedrock_v*.java` of each version: they say which serializer it
uses, and can replace a type map, a helper or the recipient without a change in the packet. Port every field and every
condition. Bytes that nobody has read are no field.

## A packet

```rust
use crate::wire::prelude::*;

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 88, internal = true)]
pub struct SetTitlePacket {
    #[wire(VarInt)]
    pub title_type: TitleType,
    pub text: String,
    // ...
    #[since(448)]
    pub xuid: String,
}
```

- `internal = true` is for the packets of this crate.
- `#[since(N)]` is a field from version N on, `#[until(N)]` one up to the version before N. A version without the field
  reads its default. **2168 is two codecs in Java:** 26.44 uses `Bedrock_v2168_hotfix4`, 26.40 to 26.43 the plain one. An
  attribute only sees the number, so 2168 is the hotfix in this crate. Only a removed score differs, and in that the plain
  one is like 2169, so `update_codec` in `crates/geyserite-core/src/network/upstream.rs` gives 2169 to the older ones.
- `#[wire(X)]` names a codec of `wire.rs` if the one of the type is wrong. Without it an `i32` is `VarInts.writeInt`, and
  the other numbers are little-endian with a fixed width. **Compare each number with the call in Java.** `VarInt` and
  `VarUint` are different, and small numbers in a test can look right with the wrong width.
- An enum always names its codec, as Java writes some as a byte, some as a VarInt and some as their name. `wire_enum!`
  makes one from its ids, `wire_id!` is for one that already has `TryFrom`.
- Codecs go into each other: `List<Own, 256>`, `Opt<VarUlong>`, `MaxString<128>`. What a client sends has the limit that
  Java has. `Vec<T>` and `String` already have the usual ones.

For structs inside of a packet there is `#[derive(Wire)]`, with the same attributes. For an enum whose variants have
different fields, `#[tag(VarUint)]` is the codec of the number in front, and `#[id(3)]` the number of a variant.
`packet/clientbound_update_sound_data.rs` has one.

## When attributes aren't enough

Take the first that fits:

1. **One field is written in a special way:** a type with `impl Codec<T>`, next to the packet. `SourceName` in `animate.rs`
   writes an enum as a text that can be missing. If several packets need it, it belongs into `wire.rs`.
2. **What follows depends on a number in front of it:** an enum with `#[derive(Wire)]` and `#[tag(...)]`.
3. **Fields depend on others that aren't next to them:** `impl VersionedPacket` by hand, as in `packet/set_score.rs`. Read
   with methods that check the length. The `get_*` of `bytes` panic, so there you call `need` first, as `packet/sub_chunk.rs`
   does.
4. **A version shares nothing with the ones before:** `#[serializer_override(since = N, module = "...")]` sends it to a
   module with `serialize` and `deserialize`. No packet needs it right now.

Many older packets have an `impl VersionedPacket` though attributes would do. Don't take them as an example.

## A new packet

1. Write `packet/<name>.rs` with the `Ported from:` header, and put it into `packet/mod.rs`, `mod` and `pub use`.
2. Add its line to the `packets!` list in `codec/packets.rs`: `341 LocatorBarPacket Client 944..;`. If a version takes the
   packet out (`deregisterPacket`), its number stands behind the dots.
3. Make bytes for it, see below.
4. If the client sends it, bring it to its translator in `crates/geyserite-core/src/network/handler.rs`. If the server sends
   it, the core has to use it. `bun run parity` in `tools/port-analyzer` compares ids, recipients and translators
   with Java.

## A new version

1. Add it to `CODECS` in `codec/versions.rs`. Geyser says which versions players can have:
   `SUPPORTED_PROTOCOLS` in `crates/geyserite-core/src/network/protocol.rs`.
2. Go through its `Bedrock_v*.java` line by line: packets that come and go, serializers, type maps.
3. Ids of flags, sounds, particles, level events and entity data move between versions as well. `tests/type_maps.rs` compares
   them with `tests/fixtures/type_maps.tsv`, and fails if a version of `CODECS` isn't in there.
4. Add the version to `tools/java-oracle/geyser.json`, whose build of Geyser has to know it, and make both fixtures again
   with the command below.

## Tests

A packet that is written and read again proves little: a wrong width or two swapped fields are wrong both times. **The
proof is bytes that Cloudburst wrote.** `tests/fixtures/cloudburst.tsv` has random packets of every version.
`tests/cloudburst.rs` reads them, writes the same bytes again, and damages them to find panics.

```bash
cargo test -p bedrock-protocol-rs

cd tools/java-oracle && bun install
bun run oracle bedrock-codec --many 10  # new random packets, needs Java
bun run oracle bedrock-codec --store    # writes both fixtures, the packets and the ids
```

`tools/java-wire-vectors/BedrockVectors.java` makes the packets. Its head says how to run it for a single packet. Look at
what it made: a list that is always empty, or a value that Java doesn't take, tests nothing.

Test each boundary: the last version before the change and the first one with it. Usually only the newest version is
played, so nobody sees that an older one broke.
