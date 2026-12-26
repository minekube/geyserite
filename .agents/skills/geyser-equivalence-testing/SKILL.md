---
name: geyser-equivalence-testing
description: Validate Geyserite behavior through focused tests, workspace checks, mock convergence, Paper E2E, golden replay, or real-client tiers. Use when asked to test, verify parity, diagnose join progress, or establish release confidence. Do not claim tiers that were not executed.
---

# Geyser equivalence testing

Choose and execute the smallest complete verification ladder that supports the
claim being made, while recording exactly which tiers remain unverified.

## Required context

Read completely:

1. `../../../AGENTS.md`
2. [E2E guide](references/e2e-guide.md)

For golden recording/replay history or legacy repository test setup, also read
[the repository development guide](../geyser-port-batch/references/repository-development-guide.md).
When packet wire behavior changed, read only the relevant guide under
`../geyser-protocol-parity/references/`. Inspect the current harness and capture
files before running anything. Work single-agent.

## Verification ladder

Execute applicable tiers in order:

1. **Focused behavior**: unit/integration tests that exercise the changed public
   boundary, state, bytes, or packet output.
2. **Workspace integrity**: `cargo check --workspace`; use
   `cargo test --workspace` for shared/runtime changes.
3. **Mock join**: `bash e2e/auto-client/converge.sh --mock` for Bedrock login,
   session, registry, resource-pack, entity, world, inventory, or protocol work.
4. **Paper E2E**: use the repository's native or Docker Paper flow for Java
   backend behavior. Keep Paper `online-mode=false` and Geyser auth offline.
5. **Comparison with Java Geyser**, the strongest proof: the same players do the same through Geyserite and the original
   on one Paper server, and every packet they get is compared. It needs Docker.

   ```bash
   cargo test -p geyserite-test-harness --test compare -- --list
   cargo test -p geyserite-test-harness --test compare -- <scenario>...   # without a name all, half an hour
   ```

   Run the scenarios that touch the change after every batch, and all of them before a pin moves. A difference is a gap
   or gets a reason in `tests/compare/known.rs`. It only shows what the server sends: what the
   player does needs a live test. `e2e/README.md` has the rest. If the test doesn't exist in your checkout, say so.
6. **Golden replay**: validate the capture structure, replay the same inputs, and
   compare Geyserite output to a current Java Geyser golden capture.
7. **Real client/backend**: test Java 21+ Paper and an Xbox-authenticated Bedrock
   client only when explicitly authorized and credentials/environment exist. If
   a real client stalls/disconnects in a way mock convergence does not
   reproduce, see [real-client wire debugging](references/real-client-wire-debugging.md)
   for a repeatable, no-sudo diagnostic technique.

Mock convergence proves the automated join path, not exact Java Geyser packet
equivalence, real Paper compatibility, or Xbox authentication.

## Mock convergence loop

1. Run the mock convergence script once.
2. Read `e2e/auto-client/result.json`, packet logs, and Geyserite stderr.
3. Identify the first missing or malformed packet after `lastPacket`.
4. Read the corresponding Java Geyser translator and required protocol source.
5. Fix the root behavior and add a regression test.
6. Re-run. Each successful iteration should advance the packet sequence or finish.
   Two identical failures require re-reading the next Java source path, not adding
   timing sleeps or swallowing errors.

## Golden replay rules

M0 has no active CI-eligible golden corpus. The protocol-898 raw
fixtures were removed, `tests/quarantine/protocol-898/` only records them. Do not
restore, publish, or execute them. Any future golden must first satisfy `CAPTURE_ARTIFACT_POLICY.md` and its trace-v2 manifest
gate; metadata-only trace-v2 is not byte-replay evidence.

- Use a Java Geyser capture from the same supported Java and Bedrock protocol
  versions as the Rust run.
- Require all four directions: C→P, P→C, P→S, and S→P.
- Validate packet IDs and the complete-spawn markers before comparison.
- Do not capture Geyserite as the golden reference.
- Re-record when protocol versions, Java target, or the capture agent changes.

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
a mock-only success can never be mistaken for broad production parity.

## Minimum validation ladder

Use the relevant skill to select the complete validation ladder. At minimum, run
focused tests and `cargo check --workspace`. Run mock convergence after protocol,
login, registry, resource-pack, session, inventory, entity, or world changes. Run
the port analyzer before and after porting work and treat a nonzero check honestly.
