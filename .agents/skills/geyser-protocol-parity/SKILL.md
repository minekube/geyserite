---
name: geyser-protocol-parity
description: Port or review Bedrock Cloudburst and Java MCProtocolLib packet, codec, data-component, registry-order, or version-boundary changes with exact wire parity. Use for bedrock-protocol-rs or geyserite-protocol-java work. Do not use web protocol specifications as the implementation source.
---

# Geyser protocol parity

Port exact dependency-source behavior across every supported wire boundary.

## Required context

Read `../../../AGENTS.md`. When the dependency revision or submodule pin changes,
also read the
[upstream source workflow](../geyser-upstream-audit/references/upstream-source-workflow.md).
Then read exactly the relevant protocol guide:

- Bedrock: [Bedrock protocol guide](references/bedrock-protocol-guide.md)
- Java: [Java protocol guide](references/java-protocol-guide.md)

Read both only when the change crosses both protocols. Work single-agent.

## Establish the source revision

1. Identify the Geyser commit that requires the change.
2. Read its declared Cloudburst Protocol or MCProtocolLib version.
3. Compare that version with the corresponding submodule pin.
4. Fetch without pulling or checking out, and diff the exact required range.
5. Use the pinned dependency source as the implementation truth. Mojang protocol
   docs may corroborate Bedrock behavior but never replace the library source.

## Bedrock requirements

For each packet or type:

1. Read the packet definition and every serializer version from the oldest
   supported boundary through the required target.
2. Port every field, conditional, helper-model change, packet ID, direction, and
   codec registration.
3. Use the derives with `#[since]`, `#[until]` and `#[wire]`, and write a codec or the
   packet by hand only where the guide says that these aren't enough.
4. Update all core constructors and consumers. Never add a field that runtime
   callers leave semantically uninitialized.
5. Test every distinct version range with bytes that Cloudburst wrote, including the
   boundary immediately before and at each change.

## Java requirements

For each MCProtocolLib change:

1. Read the packet/data definition, reader/writer helpers, and the exact
   `MinecraftCodec` registration order.
2. Preserve packet state, registration index, field order, signedness, limits,
   optional/list encodings, and component type IDs.
3. Register every packet of the state at the place where `MinecraftCodec` has it.
   The IDs come from the order, and one that is left out moves all others behind it.
4. Test exact IDs and bytes at changed registration/model boundaries, plus the
   core translator consuming the decoded value.

## Prohibited shortcuts

- No raw byte blobs in place of required typed models.
- No newest-version-only serializers when older supported versions differ.
- No aliasing a new protocol codec to an older codec without source proof.
- No invented defaults to satisfy constructors.
- No implementation from wiki.vg, minecraft.wiki, or memory.
- No pin move before the complete dependency gap and Geyser consumers pass.

## Validation

Run focused protocol tests, `cargo test -p <protocol-crate>`, affected core tests,
`cargo check --workspace`, and the live test when login/runtime packets change.
Report a boundary matrix containing protocol versions, source serializers, field
or registration changes, Rust implementation, and tests.
