# Current-protocol local Paper proof

`paper-proof.sh` runs a bounded, offline-mode local integration proof:

```sh
e2e/gophertunnel-probe/paper-proof.sh
```

It uses gophertunnel's `protocol.CurrentProtocol` client against Geyserite and
Paper 26.2. Paper 26.2 requires Java 25, so the observer image deliberately
uses Docker's Java 25 image. This keeps the proof reproducible on developer or
CI hosts without a local Java runtime.

The proof asserts, in order: login, `DoSpawn`, internally consumed `StartGame`,
`ChunkRadiusUpdated`, and `LevelChunk`, bounded actions, and static Paper
observer events. Spawn packets are consumed by gophertunnel's private state
machine before `ReadPacket`; the pinned metadata-only fork records only their
concrete type and monotone sequence—never packets, payloads, identity,
addresses, coordinates, chat, or server error text.

Each local proof run uses a bounded synthetic nonce. Paper writes that nonce
only from the successful fixed marker-command handler, together with a
post-start-boundary timestamp. It is not a player name, UUID, XUID, token,
address, or captured command text.

This is an independent current-protocol client proof. It is not a claim of
official Xbox authentication, a real mobile-client test, or feature
equivalence with Java Geyser.
