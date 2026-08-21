# Java protocol instructions

This crate ports the exact GeyserMC/MCProtocolLib revision required by Geyser.

- Read MCProtocolLib packet/data definitions, helper readers/writers, and the exact
  `MinecraftCodec` registration order before implementing changes.
- Preserve protocol state, packet index, field order, signedness, limits,
  optional/list encodings, registry IDs, and data-component IDs.
- Packet IDs come from registration order. When only part of a registry is
  implemented, retain exact positions with explicit skips.
- Test changed IDs and wire bytes plus the core translator that consumes decoded
  values. A parser that is never exercised by runtime code is incomplete.
- Never implement from wiki.vg, minecraft.wiki, or remembered protocol behavior.
- Do not advance the MCProtocolLib pin until the entire required range and its
  Geyser consumers pass.

Use `$geyser-protocol-parity` for packet, codec, and component-model work. Read
`../../.agents/skills/geyser-protocol-parity/references/java-protocol-guide.md`
for crate architecture and registration conventions. `CLAUDE.md` aliases this
concise file.
