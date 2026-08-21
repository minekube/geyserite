# Bedrock protocol instructions

This crate ports the exact CloudburstMC/Protocol revision required by Geyser.

- Read the packet definition and every serializer version spanning supported
  protocol boundaries before editing Rust.
- Port every field, conditional, helper model, packet ID, direction, codec
  registration, and version gate. Never create a simplified packet or raw-byte
  placeholder for a required typed structure.
- Use the repository's correct serialization tier: derived version fields, manual
  value-dependent serialization, or a full version override.
- Update all core constructors and consumers when a packet model changes. Do not
  invent semantically empty defaults merely to compile.
- Add raw-wire or serialize/deserialize coverage for every distinct version range,
  including immediately before and at each changed boundary.
- Do not alias a new codec to an older version without exact source proof.
- Do not advance the Protocol pin until the complete required dependency range and
  Geyser call sites pass.

Use `$geyser-protocol-parity` for packet/codec work. Serialization architecture,
macros, tiers, and crate-specific commands are maintained in
`../../.agents/skills/geyser-protocol-parity/references/bedrock-protocol-guide.md`.
`CLAUDE.md` aliases this concise file.
