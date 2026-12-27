#!/usr/bin/env bun
/**
 * Moves Geyserite to a newer Geyser. See README.md.
 */

import { join, relative } from "path";
import { parseArgs } from "util";
import { Console, Effect } from "effect";
import { readUnread } from "./src/parity/unread.js";
import { countCompared, findProblems, type Problem, refuseDone } from "./src/sync/check.js";
import { writeLedger } from "./src/sync/ledger.js";
import { checkExtract, findMoves, findObstacles, movePins } from "./src/sync/pin.js";
import { countStates, formatPlan } from "./src/sync/plan.js";
import { readPlan, readRange } from "./src/sync/run.js";
import { compareResources, writeResources } from "./src/sync/resources.js";
import { formatStatus, readStatus, summarize } from "./src/sync/status.js";
import { findRevisions, writeKnownVersions } from "./src/sync/upstreams.js";
import { findGeyserCommit, OUTPUT, ROOT, runCommand, UsageError, writeTarget } from "./src/workspace.js";

const USAGE = `Usage: bun run sync:<command> [options]

  sync:status               How far we are behind: every upstream commit since our pins, what it touches and what is left,
                            in output/sync-status.{md,json}. Writes the plan as well
  sync:plan                 What changed from the pin to the newest Geyser, as a list of work in output/sync-plan.{md,json}
  sync:done <what>...       Remembers in data/ported.json that files are ported as they are in the target:
                            files, batches like Geyser/session, upstreams like Protocol, or --all.
                            For a file that no Rust file names, --because <reason> says why that is right.
                            --compared <who> says that somebody has read all of the files against Rust: then names that
                            Rust doesn't mention no longer keep sync:check from passing
  sync:check                Fails if anything of the range is open, not mentioned in Rust, not generated again, or if parity fails
  sync:pin                  Says whether all pins can move to the target, and why not. --write moves and stages them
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
    because: { type: "string" }, compared: { type: "string" },
    help: { type: "boolean", short: "h", default: false },
  },
});
const [command, ...targets] = positionals;

const range = readRange({
  from: options.from, to: options.to ?? (command === "plan" || command === "status" || options.write ? "newest" : "target"), fetch: !options["no-fetch"],
});
const plan = Effect.flatMap(range, (it) => readPlan(it, options.rust));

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
  if (options.because !== undefined && (options.all || chosen.some(({ batch, file }) => targets.includes(batch) || targets.includes(file.upstream)))) {
    return yield* new UsageError({ message: "--because is about files, not about a whole batch" });
  }
  const refusal = refuseDone(chosen.map((it) => it.file), options.because);
  if (refusal) return yield* new UsageError({ message: refusal });
  if (options.compared !== undefined && !options.compared.trim()) return yield* new UsageError({ message: "--compared needs a name" });
  const { because, compared } = options;
  for (const { file } of chosen) {
    (ledger[file.upstream] ??= {})[file.path] = because || compared ? { content: file.blob, ...(because && { because }), ...(compared && { compared }) } : file.blob;
  }
  yield* writeLedger(ledger);
  yield* Console.log(`${chosen.length} files are done, ${open.length - new Set(chosen.map((it) => it.file)).size} are open`);
  return true;
});

const resources = Effect.gen(function* () {
  const { to } = yield* range;
  const revisions = yield* findRevisions(ROOT, to);
  const differences = yield* compareResources(ROOT, to, revisions);
  for (const { path, problem, source } of differences) yield* Console.log(`${problem}: ${path}${source ? ` (${source})` : ""}`);
  if (differences.length === 0) yield* Console.log("All copied and generated files fit");
  if (options.write) yield* Effect.all([writeTarget(to), writeKnownVersions(revisions)]);
  if (!options.write || differences.length === 0) return differences.length === 0;
  yield* writeResources(ROOT, differences);
  yield* Console.log(`Updated ${differences.length} files. If resources/mappings changed, write the tables as well:
  GEYSERITE_WRITE_TABLES=1 cargo test -p geyserite-core --lib table_fits
GeyserIntegratedPack.mcpack has no pinned source, resources/GeyserIntegratedPack.md says how to build it.`);
  return true;
});

const showProblems = Effect.fnUntraced(function* (problems: Problem[]) {
  for (const { title, items } of problems) {
    yield* Console.log(`\n${items.length} ${title}:`);
    for (const item of items.slice(0, 40)) yield* Console.log(`  ${item}`);
    if (items.length > 40) yield* Console.log(`  and ${items.length - 40} more`);
  }
});

const inspect = Effect.gen(function* () {
  const { plan: it, rust, explained } = yield* plan;
  return { plan: it, problems: yield* findProblems({ root: ROOT, plan: it, rust, rustCommit: options.rust, explained, unread: yield* readUnread }) };
});

const check = Effect.gen(function* () {
  const { plan: it, problems } = yield* inspect;
  yield* showProblems(problems);
  const { files, names } = countCompared(it);
  if (files > 0) yield* Console.log(`\n${files} files are done because somebody has compared them. Rust doesn't mention ${names} names in them.`);
  yield* Console.log(problems.length > 0 ? `\nThe pin can't move to ${it.geyser.to} yet.`
    : `Nothing of the range is left, bun run sync:pin moves the pins to ${it.geyser.to}.`);
  return problems.length === 0;
});

const pin = Effect.gen(function* () {
  const { plan: it, problems } = yield* inspect;
  const moves = findMoves(it);
  if (moves.length === 0) {
    yield* Console.log(`The pins are at ${it.geyser.to} and what belongs to it`);
    return true;
  }
  for (const { name, from, to, how } of moves) yield* Console.log(`${name.padEnd(14)}${from} -> ${to}${how ? ` (${how})` : ""}`);
  const all = [...problems, ...(yield* findObstacles(ROOT, moves)), ...(yield* checkExtract(ROOT, it.geyser.to))];
  yield* showProblems(all);
  if (all.length > 0) {
    yield* Console.log("\nRefused, nothing was changed.");
    return false;
  }
  if (!options.write) {
    yield* Console.log("\nNothing stands in the way, and nothing was changed. --write moves them.");
    return true;
  }
  yield* movePins(ROOT, it.geyser.to, moves);
  yield* Console.log("\nThe pins and data/ are staged. The tests of the skill geyser-equivalence-testing have to pass before the commit.");
  return true;
});

const commands: Record<string, Effect.Effect<boolean, { message: string }>> = { status: showStatus, plan: writePlan, done: markDone, check, pin, resources };
if (options.help || !command || !(command in commands)) {
  console.log(USAGE);
  process.exitCode = options.help ? 0 : 1;
} else runCommand(commands[command]!);
