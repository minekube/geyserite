#!/usr/bin/env bun
/**
 * Moves Geyserite to a newer Geyser. See README.md.
 */

import { join, relative } from "path";
import { parseArgs } from "util";
import { Console, Effect } from "effect";
import { readCoverage } from "./src/parity/coverage.js";
import { compareRegistrations, readGeyserSources } from "./src/parity/run.js";
import { GONE, readLedger, writeLedger } from "./src/sync/ledger.js";
import { countStates, formatPlan, makePlan } from "./src/sync/plan.js";
import { compareResources, writeResources } from "./src/sync/resources.js";
import { formatStatus, readStatus, summarize } from "./src/sync/status.js";
import { findRevisions } from "./src/sync/upstreams.js";
import { fetchUpstreams, findGeyserCommit, OUTPUT, readExplanations, readPins, readRustSources, ROOT, runCommand, UsageError, writeTarget } from "./src/workspace.js";

const USAGE = `Usage: bun run sync:<command> [options]

  sync:status               How far we are behind: every upstream commit since our pins, what it touches and what is left,
                            in output/sync-status.{md,json}. Writes the plan as well
  sync:plan                 What changed from the pin to the newest Geyser, as a list of work in output/sync-plan.{md,json}
  sync:done <what>...       Remembers in data/ported.json that files are ported as they are in the target:
                            files, batches like Geyser/session, upstreams like Protocol, or --all
  sync:check                Fails if anything of the range is open, not mentioned in Rust, or not generated again
  sync:resources            Lists copied and generated files that differ from the target, --write updates them

  --from <commit>   Geyser commit to start from (default: our pin)
  --to <commit>     Geyser commit to move to (default: the newest one for sync:status, sync:plan and sync:resources --write,
                    for the others the one in data/target.json, which sync:resources --write sets)
  --no-fetch        Take the commits that are already there
  --rust <commit>   Compare with an older commit of this repository instead of the working tree`;

const { values: options, positionals } = parseArgs({
  allowPositionals: true,
  options: {
    from: { type: "string" }, to: { type: "string" }, rust: { type: "string" },
    "no-fetch": { type: "boolean", default: false }, write: { type: "boolean", default: false }, all: { type: "boolean", default: false },
    help: { type: "boolean", short: "h", default: false },
  },
});
const [command, ...targets] = positionals;

const range = Effect.gen(function* () {
  if (!options["no-fetch"]) yield* fetchUpstreams;
  const { geyser, pins } = yield* readPins;
  const [from, to] = yield* Effect.all([findGeyserCommit(options.from ?? geyser), findGeyserCommit(options.to ?? (command === "plan" || command === "status" || options.write ? "newest" : "target"))]);
  return { from, to, pins };
});

const plan = Effect.gen(function* () {
  const { from, to, pins } = yield* range;
  const [rust, ledger, explained, coverage] = yield* Effect.all([readRustSources(options.rust), readLedger, readExplanations, readCoverage], { concurrency: 4 });
  return { plan: yield* makePlan({ root: ROOT, from, to, rust, ledger, explained, coverage, pins }), rust, ledger };
});

const writeReport = (name: string, text: string, data: unknown) =>
  Effect.promise(() => Promise.all([Bun.write(join(OUTPUT, `${name}.md`), text), Bun.write(join(OUTPUT, `${name}.json`), `${JSON.stringify(data, null, 1)}\n`)]));

const showStatus = Effect.gen(function* () {
  const { plan: it } = yield* plan;
  const status = yield* readStatus(ROOT, it, yield* findGeyserCommit("target"));
  yield* writeReport("sync-plan", formatPlan(it), it);
  yield* writeReport("sync-status", formatStatus(status, it), status);
  yield* Console.log(summarize(status, it));
  yield* Console.log(`\nEvery commit is in ${relative(process.cwd(), join(OUTPUT, "sync-status.md"))}, every file in sync-plan.md`);
  return true;
});

const writePlan = Effect.gen(function* () {
  const { plan: it } = yield* plan;
  const file = join(OUTPUT, "sync-plan");
  yield* writeReport("sync-plan", formatPlan(it), it);
  const { open, done } = countStates(it);
  yield* Console.log(formatPlan(it).split("\n## 1. ")[0]);
  yield* Console.log(`${open} open, ${done} done. Written to ${relative(process.cwd(), file)}.md and .json`);
  return true;
});

const markDone = Effect.gen(function* () {
  const { plan: it, ledger } = yield* plan;
  const open = it.batches.flatMap((batch) => batch.files.filter((file) => file.state === "open").map((file) => ({ batch: batch.name, file })));
  const fits = (target: string) => open.filter(({ batch, file }) => batch === target || file.upstream === target || file.path === target || file.path.endsWith(`/${target}`));
  if (!options.all && targets.length === 0) return yield* new UsageError({ message: `Name files, batches or upstreams, or give --all\n\n${USAGE}` });
  for (const target of targets) {
    if (fits(target).length === 0) return yield* new UsageError({ message: `No open file or batch ${target}` });
  }
  const chosen = options.all ? open : targets.flatMap(fits);
  for (const { file } of chosen) (ledger[file.upstream] ??= {})[file.path] = file.blob;
  yield* writeLedger(ledger);
  yield* Console.log(`${chosen.length} files are done, ${open.length - new Set(chosen.map((it) => it.file)).size} are open`);
  return true;
});

const resources = Effect.gen(function* () {
  const { to } = yield* range;
  const differences = yield* compareResources(ROOT, to, yield* findRevisions(ROOT, to));
  for (const { path, problem, source } of differences) yield* Console.log(`${problem}: ${path}${source ? ` (${source})` : ""}`);
  if (differences.length === 0) yield* Console.log("All copied and generated files fit");
  if (options.write) yield* writeTarget(to);
  if (!options.write || differences.length === 0) return differences.length === 0;
  yield* writeResources(ROOT, differences);
  yield* Console.log(`Updated ${differences.length} files. If resources/mappings changed, write the tables as well:
  GEYSERITE_WRITE_TABLES=1 cargo test -p geyserite-core --lib table_fits
GeyserIntegratedPack.mcpack has no pinned source, resources/GeyserIntegratedPack.md says how to build it.`);
  return true;
});

const check = Effect.gen(function* () {
  const { plan: it, rust } = yield* plan;
  const revisions = it.revisions.map(({ after }) => after);
  const [java, differences] = yield* Effect.all([readGeyserSources(it.geyser.to), compareResources(ROOT, it.geyser.to, revisions)], { concurrency: 2 });
  const registrations = yield* compareRegistrations(java, rust, revisions);
  const problems: { title: string; items: string[] }[] = [];
  const add = (title: string, items: string[]) => items.length > 0 && problems.push({ title, items });

  const files = it.batches.flatMap((batch) => batch.files);
  add("files of the range are open (bun run sync:done <file> after porting one)", files.filter((file) => file.state === "open").map((file) => `${file.upstream}: ${file.path}`));
  add("new things in files that are done aren't mentioned in Rust (port them, or explain them in data/explained.json)", files.filter((file) => file.state === "done")
    .flatMap((file) => file.missing.map((it) => ({ file, ...it })))
    // First what no Rust file has at all
    .sort((a, b) => Number(a.distance === "elsewhere") - Number(b.distance === "elsewhere"))
    .map(({ file, line, kind, value, distance }) => `${file.path}:${line} ${kind} ${value}${distance === "elsewhere" ? " (only in Rust files of other classes)" : ""}`));
  add("files that Java has deleted are still named by Rust files", files.filter((file) => file.blob === GONE && file.rust.length > 0).map((file) => `${file.path}: ${file.rust.join(", ")}`));
  add("copied or generated files differ (bun run sync:resources --write)", differences.map((file) => `${file.problem}: ${file.path}`));
  add("registrations differ", registrations.map((finding) => `${finding.subject}: ${finding.problem} (${finding.rust})`));
  add("dependencies have a version whose commit wasn't found, look them up", it.revisions
    .filter(({ before, after }) => !after.commit && before.version !== after.version).map(({ name, after }) => `${name} ${after.version}`));
  for (const { title, items } of problems) {
    yield* Console.log(`\n${items.length} ${title}:`);
    for (const item of items.slice(0, 40)) yield* Console.log(`  ${item}`);
    if (items.length > 40) yield* Console.log(`  and ${items.length - 40} more, see bun run sync:plan`);
  }
  if (problems.length > 0) {
    yield* Console.log(`\nThe pin can't move to ${it.geyser.to} yet.`);
    return false;
  }
  yield* Console.log(`Nothing of the range is left. The pins that belong together:\n  Geyser ${it.geyser.to}`);
  for (const { name, after, pinned } of it.revisions) {
    if (after.commit && name !== "languages") yield* Console.log(`  ${name} ${after.commit}${after.commit === pinned ? "" : `  (is ${pinned})`}`);
  }
  yield* Console.log("After moving them, write {} to data/ported.json. The tests of the skill geyser-equivalence-testing still have to pass.");
  return true;
});

const commands: Record<string, Effect.Effect<boolean, { message: string }>> = { status: showStatus, plan: writePlan, done: markDone, check, resources };
if (options.help || !command || !(command in commands)) {
  console.log(USAGE);
  process.exitCode = options.help ? 0 : 1;
} else runCommand(commands[command]!);
