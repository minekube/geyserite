# End-to-end testing instructions

[README.md](README.md) lists the tests, what each one proves and how to run it.

- Players are made up and Paper runs with `online-mode=false`. Use a real Xbox or Microsoft account only if the
  user asks for exactly that.
- Start with focused tests of the crate. After changes to the login, the session, the world, entities, items or
  packets, run the scenarios that cover them: `cargo test -p geyserite-test-harness --test live -- <names>`.
- A passing scenario proves what it checks, for clients in Rust on a Paper server. It proves nothing about a real
  phone or console, Xbox accounts, or that every packet equals the one of the Java Geyser.
- Recordings of packets stay out of the repository and of workflow artifacts, see
  [what a trace may contain](../crates/geyserite-debug/README.md#what-a-trace-may-contain).
- Wait for what has to happen, never for a fixed time. Use free ports, and remove what a test started.
- Find the first missing or wrong packet in the logs and in the source. Do not hide a failure with a pause, a
  swallowed error or a weaker check.

Use `$geyser-equivalence-testing` to choose the tests and to report them.
`CLAUDE.md` aliases this file.
