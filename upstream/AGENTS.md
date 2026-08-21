# Upstream reference instructions

This directory contains read-only source submodules. Never edit upstream source.

- Geyser is the primary trigger. Its dependency declarations decide which exact
  Cloudburst Protocol, MCProtocolLib, mappings, and MinecraftAuth revisions matter.
- Fetch remotes for inspection; do not pull or checkout a new pin while auditing.
- A submodule pin is project memory: it must represent a completely ported and
  verified contiguous state, never work merely inspected or partially implemented.
- Audit net changes between the current pin and a descendant target. Verify
  ancestry and dependency bumps before classifying files.
- Use source from the exact required revision. Web protocol specifications are not
  implementation sources.

Use `$geyser-upstream-audit` for read-only range analysis and
`$geyser-port-batch` for implementation and pin advancement. Read `CLAUDE.md`
completely when either skill selects this subsystem; it contains the detailed
fetch, ancestry, batching, dependency, and pin workflow.
