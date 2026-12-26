---
name: geyser-equivalence-testing
description: Validate Geyserite behavior through focused tests, workspace checks, players on a real Paper server, the comparison with Java Geyser, or real clients. Use when asked to test, verify parity, diagnose join progress, or establish release confidence. Do not claim tiers that were not executed.
---

# Geyser equivalence testing

Choose and execute the smallest complete verification ladder that supports the
claim being made, while recording exactly which tiers remain unverified.

## Required context

Read completely:

1. `../../../AGENTS.md`
2. [E2E guide](references/e2e-guide.md)
3. [What a test proves](references/what-a-test-proves.md), before you write a test or rely on one

When packet wire behavior changed, read only the relevant guide under
`../geyser-protocol-parity/references/`. Work single-agent.

## Verification ladder

Execute applicable tiers in order:

1. **Focused behavior**: unit/integration tests that exercise the changed public
   boundary, state, bytes, or packet output.
   For translators, codecs, items, blocks and inventories, `bun run oracle` in
   `tools/java-oracle` asks the classes of the Java Geyser itself and compares their
   answers with ours. Its README tells how to choose a topic, and what to do after
   the pin moved. The answers are in the repository, so `cargo test` compares them, too.
2. **Workspace integrity**: `cargo check --workspace`; use
   `cargo test --workspace` for shared/runtime changes.
3. **Players on a real server**: `cargo test -p geyserite-test-harness --test live` for login, session, registry,
   resource-pack, entity, world, inventory, or protocol work. `e2e/README.md` lists the scenarios. It needs Docker.
4. **Misbehaving clients and servers**: `--test hostile` and `--test decoding` for code that reads what others send.
5. **Comparison with Java Geyser**, the strongest proof: the same players do the same through Geyserite and the original
   on one Paper server, and every packet they get is compared. It needs Docker.

   ```bash
   cargo test -p geyserite-test-harness --test compare -- --list
   cargo test -p geyserite-test-harness --test compare -- <scenario>...   # without a name all, half an hour
   ```

   Run the scenarios that touch the change after every batch, and all of them before a pin moves. A difference is a gap
   or gets a reason in `tests/compare/known.rs`. It only shows what the server sends: what the
   player does needs a live test. `e2e/README.md` has the rest. If the test doesn't exist in your checkout, say so.
6. **Real client**: a Bedrock client that is signed in to Xbox, only when explicitly authorized. Follow the
   [steps for the real client](references/real-client-test.md). If it stalls or disconnects where the other tiers
   don't, see [real-client wire debugging](references/real-client-wire-debugging.md).

No tier proves what a later one is for: players of our own client accept what the real game may refuse.

If a player doesn't get in, read the log of the proxy (`target/tmp/proxy.log`) and find the first packet that is missing
or malformed. Then read the Java translator of it. Two identical failures mean to read the next Java source on the way,
not to add a sleep or to swallow an error.

## Test quality and cleanup

Tests must execute behavior; source greps are not behavioral proof. Use bounded
timeouts, clean up clients/processes/containers, avoid occupied ports, and retain
diagnostic artifacts on failure. Do not use Xbox/Microsoft authentication for
ordinary local testing.

## Keep the levels of proof

`tools/port-analyzer/data/coverage.json` says for each class what has shown that it works. Raise a class only after that
tier has run and has checked what the class is for, and lower it if its tests went away.

## Report

For every tier, report command, exit status, relevant counts/timing, artifact
paths, and result. End with separate **Proven** and **Not yet proven** sections so
a success of a lower tier can never be mistaken for broad production parity.

## Minimum validation ladder

Use the relevant skill to select the complete validation ladder. At minimum, run
focused tests and `cargo check --workspace`. Run the live test after protocol,
login, registry, resource-pack, session, inventory, entity, or world changes. Run
the port analyzer before and after porting work and treat a nonzero check honestly.
