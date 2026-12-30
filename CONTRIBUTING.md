# Contributing

Thank you for helping. Geyserite does what [Geyser](https://github.com/GeyserMC/Geyser) does, so most changes start with
reading Java.

## Something is wrong

First try the same with Geyser Standalone. If it is wrong there as well, please tell
[GeyserMC](https://github.com/GeyserMC/Geyser/issues): we take over their fix. If only Geyserite does it, open an issue with
the versions of Geyserite, of the Java server and of the Bedrock client, what you did, and what you saw instead of what.
`geyser dump offline` in the console writes much of it to a file. Read it before you share it, and never attach packet captures: they
contain logins.

Something that would let others harm servers or players does not belong in an issue, see [SECURITY.md](SECURITY.md).

## Changing the code

```bash
git clone --recurse-submodules https://github.com/minekube/geyserite   # with the Java sources, in upstream/
cargo test -p geyserite-core                                           # the tests of what you changed
tools/check.sh                                                         # format, lints and packages, the same as in CI
```

[docs/building.md](docs/building.md) says how to build faster.

- Geyser is right. Read the whole Java class first, then port all of it, with its conditions, limits and order of packets. Wikis
  about the protocol are not a source.
- The Java source is in `upstream/`, at the version that the code follows. `gradle/libs.versions.toml` of Geyser names the libraries that
  belong to it. Don't move the submodules, that is the last step of porting a new version.
- If Geyserite has to differ, say why in a comment.
- The first lines of a ported file name the Java file it comes from (`//! Ported from: ...`). The port analyzer finds
  gaps with them, `cd tools/port-analyzer && bun install && bun run extract`.
- A test shows what happens: packets, bytes or state. Port the Java test if there is one.
- Only Standalone is ported, not the plugins of Geyser for Spigot, Velocity and others. [`plugins`](plugins/README.md) has our own, which only start the program.
- Commits are called `port: <area> - <what>`, `fix: ...` or `docs: ...`. `CHANGELOG.md` is written by a tool.

## Licenses

What you contribute is under the license of the crate it goes into: MIT for most, Apache 2.0 for the protocol of Bedrock, RakNet and NBT, and the LGPL,
version 3 or later, for `geyserite-minecraft-auth`. Code of [MinecraftAuth](https://github.com/RaphiMC/MinecraftAuth) only belongs in that crate. If you
bring code from somewhere else, say from where in the file, and add it to [NOTICE](NOTICE).

[AGENTS.md](AGENTS.md) has the same rules in more detail, for people and for coding agents. [e2e/README.md](e2e/README.md) explains the
tests with real servers.
